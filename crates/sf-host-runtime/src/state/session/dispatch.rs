use super::*;

impl BackendState {
    pub(super) fn dispatch_body(
        &mut self,
        session: &BackendSession,
        request: RequestBody,
    ) -> Result<(ResponseBody, Vec<PublishedEvent>), BackendStateError> {
        self.require_available_workspace(&session.workspace_id)?;
        match request {
            RequestBody::WorkbenchGet(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                let workspace = self.workspace_mut(session)?;
                Ok((
                    ResponseBody::WorkbenchGet(workbench_state::snapshot(&workspace.workbench)?),
                    Vec::new(),
                ))
            }
            RequestBody::WorkbenchPut(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                let current = self.workspace(session)?.workbench.view.as_ref().cloned();
                let view = workbench_state::parse_update_view(request.view, current.as_ref())?;
                workbench_state::validate_workspace(&view, &request.workspace_id)?;
                let workspace = self.workspace_mut(session)?;
                if workspace.workbench.revision == request.expected_revision {
                    workspace
                        .events
                        .watermark()
                        .checked_next()
                        .ok_or(BackendStateError::CounterOverflow)?;
                }
                match workspace.workbench.update(request.expected_revision, view) {
                    Ok(revision) => {
                        let snapshot = workbench_state::snapshot(&workspace.workbench)?;
                        let event = workspace.publish(EventBody::WorkbenchChanged {
                            workspace_id: request.workspace_id,
                            revision,
                        })?;
                        Ok((
                            ResponseBody::WorkbenchPut(
                                sf_protocol::wire::WorkbenchPutResponse::Updated(snapshot),
                            ),
                            vec![event],
                        ))
                    }
                    Err(sf_protocol::workbench::ViewUpdateError::Conflict { .. }) => {
                        let snapshot = workbench_state::snapshot(&workspace.workbench)?;
                        Ok((
                            ResponseBody::WorkbenchPut(
                                sf_protocol::wire::WorkbenchPutResponse::Conflict(snapshot),
                            ),
                            Vec::new(),
                        ))
                    }
                    Err(sf_protocol::workbench::ViewUpdateError::RevisionOverflow) => {
                        Err(BackendStateError::CounterOverflow)
                    }
                }
            }
            RequestBody::CreateDirectory(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                let workspace = self.workspace_mut(session)?;
                let directory = workspace.resolver.resolve_new_file(&request.path)?;
                workspace.files.create_directory(&directory)?;
                let event = workspace.publish(EventBody::WorkspaceChanged {
                    workspace_id: request.workspace_id,
                })?;
                Ok((
                    ResponseBody::CreateDirectory(sf_protocol::wire::CreateDirectoryResponse {
                        path: request.path,
                    }),
                    vec![event],
                ))
            }
            RequestBody::HostExtensionEvent(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                let workspace_id = request.workspace_id.clone();
                let (events, sequence) = self.publish_extension_event(
                    &workspace_id,
                    &request.extension_id,
                    &request.topic,
                    request.payload,
                )?;
                Ok((
                    ResponseBody::HostExtensionEvent(
                        sf_protocol::wire::HostExtensionEventResponse {
                            workspace_id,
                            extension_id: request.extension_id,
                            topic: request.topic,
                            event_sequence: sequence,
                        },
                    ),
                    events,
                ))
            }
            RequestBody::WorkspaceExecute(_)
            | RequestBody::HostRegister(_)
            | RequestBody::HostWorktree(_)
            | RequestBody::HostInvite(_)
            | RequestBody::HostAddressList(_)
            | RequestBody::HostDeviceList(_)
            | RequestBody::HostDeviceRevoke(_)
            | RequestBody::HostExtensions(_)
            | RequestBody::HostExtensionSetEnabled(_)
            | RequestBody::HostExtensionCapabilities(_)
            | RequestBody::HostExtensionSetCapability(_)
            | RequestBody::HostExtensionDispatch(_)
            | RequestBody::DocumentRelocate(_) => Err(BackendStateError::Unsupported),
            RequestBody::DocumentUntitled(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                self.document_untitled(session)
            }
            RequestBody::DocumentInspect(request) => {
                self.require_connected(session)?;
                self.document_inspect(session, request.document_id)
            }
            RequestBody::DocumentSaveAs(request) => {
                self.require_connected(session)?;
                self.document_save_as(session, request)
            }
            RequestBody::DocumentReload(request) => {
                self.require_connected(session)?;
                self.document_reload(session, request.document_id, request.base_revision)
            }
            RequestBody::DocumentDiscard(request) => {
                self.require_connected(session)?;
                self.document_discard(session, request)
            }
            RequestBody::WorkspaceList(_) => self.workspace_list(session),
            RequestBody::WorkspaceConnect(request) => {
                self.workspace_connect(session, request.workspace_id)
            }
            RequestBody::WorkspaceClose(request) => {
                self.workspace_close(session, request.workspace_id)
            }
            RequestBody::WorkspaceViewSubscribe(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                let workspace = self.workspace_mut(session)?;
                let snapshot = workspace.view.subscribe(&session.session_id);
                Ok((ResponseBody::WorkspaceViewSubscribe(snapshot), Vec::new()))
            }
            RequestBody::WorkspaceViewUnsubscribe(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                let workspace = self.workspace_mut(session)?;
                workspace.view.unsubscribe(&session.session_id);
                Ok((
                    ResponseBody::WorkspaceViewUnsubscribe(
                        sf_protocol::wire::WorkspaceViewUnsubscribeResponse {
                            workspace_id: request.workspace_id,
                        },
                    ),
                    Vec::new(),
                ))
            }
            RequestBody::WorkspaceViewUpdate(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                workbench_state::validate_session_view(&request.view)?;
                let workspace = self.workspace_mut(session)?;
                let update = workspace.view.update(request.view)?;
                let response = ResponseBody::WorkspaceViewUpdate(
                    sf_protocol::wire::WorkspaceViewUpdateResponse {
                        revision: update.revision,
                    },
                );
                let events = match update.broadcast {
                    Some(view) => vec![workspace.publish(EventBody::WorkspaceViewChanged {
                        workspace_id: request.workspace_id,
                        revision: update.revision,
                        view: Some(view),
                    })?],
                    None => Vec::new(),
                };
                Ok((response, events))
            }
            RequestBody::FileTree(request) => {
                self.require_connected(session)?;
                self.file_tree(session, request.path)
            }
            // 検索は BackendService が worker の外で準備・実行する。
            RequestBody::WorkspaceSearch(_) => Err(BackendStateError::Unsupported),
            RequestBody::DocumentOpen(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                self.document_open(session, request.path)
            }
            RequestBody::DocumentCreate(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                self.document_create(session, request.path, request.encoding, request.content)
            }
            RequestBody::DocumentEdit(request) => {
                self.require_connected(session)?;
                self.document_edit(session, request)
            }
            RequestBody::DocumentClaim(request) => {
                self.require_connected(session)?;
                self.document_claim(session, request)
            }
            RequestBody::DocumentRelease(request) => {
                self.require_connected(session)?;
                self.document_release(session, request)
            }
            RequestBody::DocumentSave(request) => {
                self.require_connected(session)?;
                self.document_save(session, request.document_id, request.base_revision)
            }
            RequestBody::DocumentUndo(request) => {
                self.require_connected(session)?;
                self.document_history(session, request.document_id, request.base_revision, true)
            }
            RequestBody::DocumentRedo(request) => {
                self.require_connected(session)?;
                self.document_history(session, request.document_id, request.base_revision, false)
            }
            RequestBody::DocumentClose(request) => {
                self.require_connected(session)?;
                self.document_close(session, request.document_id)
            }
            RequestBody::SnapshotResync(request) => {
                self.require_workspace(session, &request.workspace_id)?;
                self.require_connected(session)?;
                self.snapshot(session)
            }
            // Terminal と実行ターゲットは Host が port 越しに処理する。Runtime の
            // 正規状態には載らない。
            RequestBody::Terminal(_)
            | RequestBody::WorkspaceTargets(_)
            | RequestBody::WorkspaceTargetsSelect(_)
            | RequestBody::WorkspaceTargetsCreate(_)
            | RequestBody::WorkspaceTargetsDestroy(_)
            | RequestBody::WorkspaceTargetsFsRead(_)
            | RequestBody::WorkspaceTargetsFsWrite(_)
            | RequestBody::WorkspaceTargetsPorts(_)
            | RequestBody::WorkspaceTargetsExecStart(_)
            | RequestBody::WorkspaceTargetsExecPoll(_)
            | RequestBody::WorkspaceTargetsExecCancel(_)
            | RequestBody::HostV2PanelsList(_)
            | RequestBody::HostV2PanelsAction(_) => Err(BackendStateError::WorkspaceNotConnected),
        }
    }
}
