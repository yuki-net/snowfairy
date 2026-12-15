use super::*;

impl sf_protocol::terminal::TerminalBackend for HostTerminals {
    fn start(
        &self,
        cwd: &Path,
        columns: u16,
        rows: u16,
    ) -> Result<TerminalId, sf_protocol::terminal::TerminalError> {
        self.start_profile(cwd, columns, rows, None)
    }

    fn start_profile(
        &self,
        cwd: &Path,
        columns: u16,
        rows: u16,
        profile: Option<&TerminalProfileId>,
    ) -> Result<TerminalId, sf_protocol::terminal::TerminalError> {
        let located = self.locate(cwd)?;
        let id = match &self.embedded {
            Some(service) => service.start(
                located.workspace.as_str(),
                EMBEDDED,
                cwd,
                columns,
                rows,
                profile,
            )?,
            None => {
                let response = self.request(
                    &located.workspace,
                    TerminalRequest::StartProfile {
                        workspace_id: located.workspace.clone(),
                        cwd: located.relative.clone(),
                        columns,
                        rows,
                        profile: profile.cloned(),
                    },
                )?;
                let TerminalResponse::Started { id } = response else {
                    return Err(unexpected());
                };
                id
            }
        };
        self.remember(&id, &located)?;
        self.subscribe(located.workspace.clone());
        Ok(id)
    }

    fn profiles(
        &self,
        cwd: &Path,
    ) -> Result<TerminalProfiles, sf_protocol::terminal::TerminalError> {
        let located = self.locate(cwd)?;
        match &self.embedded {
            Some(service) => service.profiles_for(located.workspace.as_str(), cwd),
            None => {
                let response = self.request(
                    &located.workspace,
                    TerminalRequest::Profiles {
                        workspace_id: located.workspace.clone(),
                        cwd: located.relative.clone(),
                    },
                )?;
                let TerminalResponse::Profiles { profiles } = response else {
                    return Err(unexpected());
                };
                Ok(profiles)
            }
        }
    }

    fn list(
        &self,
        cwd: &Path,
    ) -> Result<Vec<TerminalSnapshot>, sf_protocol::terminal::TerminalError> {
        let located = self.locate(cwd)?;
        match &self.embedded {
            Some(service) => service.list(located.workspace.as_str(), cwd),
            None => {
                let response = self.request(
                    &located.workspace,
                    TerminalRequest::List {
                        workspace_id: located.workspace.clone(),
                        cwd: located.relative.clone(),
                    },
                )?;
                let TerminalResponse::Sessions { sessions } = response else {
                    return Err(unexpected());
                };
                let sessions = sessions
                    .into_iter()
                    .map(|snapshot| {
                        self.remember(&snapshot.id, &located).ok();
                        rebase_snapshot(snapshot, &located.root)
                    })
                    .collect();
                Ok(sessions)
            }
        }
    }

    fn attach(
        &self,
        cwd: &Path,
        id: &TerminalId,
    ) -> Result<TerminalSnapshot, sf_protocol::terminal::TerminalError> {
        let located = self.locate(cwd)?;
        let snapshot = match &self.embedded {
            Some(service) => service.attach(located.workspace.as_str(), id)?,
            None => {
                let response = self.request(
                    &located.workspace,
                    TerminalRequest::Attach {
                        workspace_id: located.workspace.clone(),
                        cwd: located.relative.clone(),
                        id: id.clone(),
                    },
                )?;
                let TerminalResponse::Attached { snapshot } = response else {
                    return Err(unexpected());
                };
                rebase_snapshot(snapshot, &located.root)
            }
        };
        self.remember(id, &located)?;
        self.subscribe(located.workspace.clone());
        Ok(snapshot)
    }

    fn input(
        &self,
        id: &TerminalId,
        input: &TerminalInput,
    ) -> Result<(), sf_protocol::terminal::TerminalError> {
        let located = self.session(id)?;
        match &self.embedded {
            Some(service) => service.input(located.workspace.as_str(), EMBEDDED, id, input),
            None => self.complete(TerminalRequest::Input {
                workspace_id: located.workspace,
                id: id.clone(),
                input: input.clone(),
            }),
        }
    }

    fn resize(
        &self,
        id: &TerminalId,
        columns: u16,
        rows: u16,
    ) -> Result<(), sf_protocol::terminal::TerminalError> {
        let located = self.session(id)?;
        match &self.embedded {
            Some(service) => {
                service.resize(located.workspace.as_str(), EMBEDDED, id, columns, rows)
            }
            None => self.complete(TerminalRequest::Resize {
                workspace_id: located.workspace,
                id: id.clone(),
                columns,
                rows,
            }),
        }
    }

    fn drain(
        &self,
        id: &TerminalId,
    ) -> Result<Vec<TerminalEvent>, sf_protocol::terminal::TerminalError> {
        let mut outputs =
            self.pushed.outputs.lock().map_err(|_| {
                sf_protocol::terminal::TerminalError::new("Terminal state lock failed")
            })?;
        Ok(outputs
            .get_mut(id.as_str())
            .map(std::mem::take)
            .unwrap_or_default())
    }

    fn terminate(&self, id: &TerminalId) -> Result<(), sf_protocol::terminal::TerminalError> {
        let located = self.session(id)?;
        match &self.embedded {
            Some(service) => service.terminate(located.workspace.as_str(), EMBEDDED, id),
            None => self.complete(TerminalRequest::Terminate {
                workspace_id: located.workspace,
                id: id.clone(),
            }),
        }?;
        self.pushed.forget(id.as_str());
        Ok(())
    }

    fn caller_id(&self) -> Option<String> {
        // in-process Host は固定の caller で操作する。リモート接続では接続の Session が caller になる。
        if self.embedded.is_some() {
            return Some(EMBEDDED.to_owned());
        }
        self.connections
            .session_id()
            .map(|session| session.as_str().to_owned())
    }

    fn claim(&self, id: &TerminalId) -> Result<(), sf_protocol::terminal::TerminalError> {
        let located = self.session(id)?;
        match &self.embedded {
            Some(service) => service.claim(located.workspace.as_str(), EMBEDDED, id),
            None => self.complete(TerminalRequest::Claim {
                workspace_id: located.workspace,
                id: id.clone(),
            }),
        }
    }

    fn release(&self, id: &TerminalId) -> Result<(), sf_protocol::terminal::TerminalError> {
        let located = self.session(id)?;
        match &self.embedded {
            Some(service) => service.release(located.workspace.as_str(), EMBEDDED, id),
            None => self.complete(TerminalRequest::Release {
                workspace_id: located.workspace,
                id: id.clone(),
            }),
        }
    }

    fn changes(&self) -> Option<futures_channel::mpsc::UnboundedReceiver<()>> {
        self.changes.lock().ok()?.take()
    }
}
