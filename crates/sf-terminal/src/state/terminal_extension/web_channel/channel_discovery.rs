use super::*;

impl WebTerminalChannel {
    pub fn new(config: WebChannelConfig) -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                config,
                entries: HashMap::new(),
                discovered: Vec::new(),
                profiles: None,
                changes: Vec::new(),
                discovery_started: false,
            })),
        }
    }

    pub fn is_current(&self) -> bool {
        self.state.borrow().config.wire.is_current()
    }

    pub fn caller_id(&self) -> Option<String> {
        self.state.borrow().config.wire.caller_id()
    }

    /// profile と session 一覧の定期取得を始める。接続が無効になったら自動で止まる。
    pub fn start_discovery(&self) {
        let state = self.state.clone();
        let (wire, driver, workspace_id, display_root, validate_sessions) = {
            let mut borrowed = state.borrow_mut();
            if borrowed.discovery_started {
                return;
            }
            borrowed.discovery_started = true;
            let config = &borrowed.config;
            (
                config.wire.clone(),
                config.driver.clone(),
                config.workspace_id.clone(),
                config.display_root.clone(),
                config.validate_sessions,
            )
        };
        (driver.spawn)(Box::pin(async move {
            loop {
                if !wire.is_current() {
                    break;
                }
                if let Ok(TerminalResponse::Profiles { profiles }) = wire
                    .request(TerminalRequest::Profiles {
                        workspace_id: workspace_id.clone(),
                        cwd: None,
                    })
                    .await
                    && wire.is_current()
                {
                    let mut state = state.borrow_mut();
                    if state.profiles.as_ref() != Some(&profiles) {
                        state.profiles = Some(profiles);
                        notify(&mut state);
                    }
                }
                if let Ok(TerminalResponse::Sessions { sessions }) = wire
                    .request(TerminalRequest::List {
                        workspace_id: workspace_id.clone(),
                        cwd: None,
                    })
                    .await
                    && wire.is_current()
                    && validate_sessions(&sessions).is_ok()
                {
                    let active = state
                        .borrow()
                        .entries
                        .values()
                        .filter_map(|entry| entry.host_id.clone())
                        .collect::<Vec<_>>();
                    let found = sessions
                        .into_iter()
                        .filter(|session| {
                            !active.iter().any(|id| id.as_str() == session.id.as_str())
                        })
                        .map(|session| display_snapshot(&display_root, session))
                        .collect::<Vec<_>>();
                    let mut state = state.borrow_mut();
                    if state.discovered != found {
                        state.discovered = found;
                        notify(&mut state);
                    }
                }
                (driver.wait)(DISCOVERY_INTERVAL_MS).await;
            }
        }));
    }

    /// 新しい Terminal を開始する。`id` は client 側で発行したローカル ID。
    pub fn start(
        &self,
        id: TerminalId,
        cwd: Option<WorkspaceRelativePath>,
        size: TerminalSize,
        profile: Option<TerminalProfileId>,
    ) -> Result<TerminalSnapshot, String> {
        validate_size(&size)?;
        let (snapshot, commands) = {
            let mut state = self.state.borrow_mut();
            if let Some(entry) = state.entries.get(id.as_str()) {
                return Ok(entry.projection.snapshot.clone());
            }
            if state.entries.len() >= MAX_TERMINALS {
                return Err("Terminal の数が上限に達しました".into());
            }
            let display_cwd = display_path(&state.config.display_root, cwd.as_ref());
            let snapshot =
                TerminalSnapshot::empty(id.clone(), display_cwd, TerminalStatus::Running, size);
            let (commands, receiver) = mpsc::channel(COMMAND_QUEUE);
            state.entries.insert(
                id.as_str().into(),
                Entry {
                    projection: Projection::new(snapshot.clone()),
                    commands,
                    host_id: None,
                },
            );
            (snapshot, receiver)
        };
        self.actor(id, cwd, None)
            .spawn_start(size, profile, commands);
        Ok(snapshot)
    }

    /// 既存の Terminal へ attach する。entry があればその snapshot を返す。
    pub fn attach(
        &self,
        id: &TerminalId,
        cwd: Option<WorkspaceRelativePath>,
        size: TerminalSize,
    ) -> Result<TerminalSnapshot, String> {
        validate_size(&size)?;
        let (snapshot, commands) = {
            let mut state = self.state.borrow_mut();
            if let Some(entry) = state.entries.get(id.as_str()) {
                return Ok(entry.projection.snapshot.clone());
            }
            if state.entries.len() >= MAX_TERMINALS {
                return Err("Terminal の数が上限に達しました".into());
            }
            let display_cwd = display_path(&state.config.display_root, cwd.as_ref());
            let snapshot =
                TerminalSnapshot::empty(id.clone(), display_cwd, TerminalStatus::Running, size);
            let (commands, receiver) = mpsc::channel(COMMAND_QUEUE);
            state.entries.insert(
                id.as_str().into(),
                Entry {
                    projection: Projection::new(snapshot.clone()),
                    commands,
                    host_id: Some(id.as_str().to_owned()),
                },
            );
            (snapshot, receiver)
        };
        self.actor(id.clone(), cwd, Some(id.as_str().to_owned()))
            .spawn_attach(commands);
        Ok(snapshot)
    }

    pub fn input(&self, id: &TerminalId, input: &TerminalInput) -> Result<(), String> {
        self.send(id, WebCommand::Input(input.clone()))
    }

    pub fn resize(&self, id: &TerminalId, size: TerminalSize) -> Result<(), String> {
        self.send(id, WebCommand::Resize(size))
    }

    pub fn claim(&self, id: &TerminalId) -> Result<(), String> {
        self.send(id, WebCommand::Claim)
    }

    pub fn release(&self, id: &TerminalId) -> Result<(), String> {
        self.send(id, WebCommand::Release)
    }

    pub fn terminate(&self, id: &TerminalId) -> Result<(), String> {
        self.send(id, WebCommand::Close)
    }

    pub(super) fn send(&self, id: &TerminalId, command: WebCommand) -> Result<(), String> {
        let mut state = self.state.borrow_mut();
        let entry = state
            .entries
            .get_mut(id.as_str())
            .ok_or("Terminal がありません")?;
        if entry.projection.finished {
            return Err("Terminal は終了しています".into());
        }
        entry
            .commands
            .try_send(command)
            .map_err(|_| "Terminal の送信待ちが一杯です".to_owned())
    }

    /// 接続の event 購読が届けた状態変化を投影へ適用する。
    ///
    /// 差分が飛んでいた場合は actor に `attach` での取り直しを要求する。
    pub fn push(&self, terminal_id: &str, event: TerminalEvent) {
        let mut state = self.state.borrow_mut();
        let Some(entry) = state
            .entries
            .values_mut()
            .find(|entry| entry.host_id.as_deref() == Some(terminal_id))
        else {
            return;
        };
        let (changed, resync) = match entry.projection.apply_events(vec![event]) {
            Ok(applied) => (applied.changed, !applied.contiguous),
            Err(error) => {
                entry.projection.fail(error);
                (true, false)
            }
        };
        if resync {
            let _ = entry.commands.try_send(WebCommand::Resync);
        }
        if changed {
            notify(&mut state);
        }
    }

    /// actor が積んだイベントを取り出す。終了した terminal は entry も消す。
    pub fn drain(&self, id: &TerminalId) -> Result<Vec<TerminalEvent>, String> {
        let mut state = self.state.borrow_mut();
        let (events, finished) = {
            let entry = state
                .entries
                .get_mut(id.as_str())
                .ok_or("Terminal がありません")?;
            (
                std::mem::take(&mut entry.projection.events),
                entry.projection.finished,
            )
        };
        if finished {
            state.entries.remove(id.as_str());
        }
        Ok(events)
    }

    pub fn profiles(&self) -> Option<TerminalProfiles> {
        self.state.borrow().profiles.clone()
    }

    pub fn discovered(&self) -> Vec<TerminalSnapshot> {
        self.state.borrow().discovered.clone()
    }

    pub fn changes(&self) -> Option<mpsc::UnboundedReceiver<()>> {
        let (sender, receiver) = mpsc::unbounded();
        self.state.borrow_mut().changes.push(sender);
        Some(receiver)
    }

    pub(super) fn actor(
        &self,
        id: TerminalId,
        cwd: Option<WorkspaceRelativePath>,
        host_id: Option<String>,
    ) -> Actor {
        Actor::new(&self.state, id, cwd, host_id)
    }
}
