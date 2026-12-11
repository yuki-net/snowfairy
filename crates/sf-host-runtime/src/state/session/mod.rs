use super::*;

mod dispatch;

impl BackendState {
    pub fn new(
        registrations: impl IntoIterator<Item = WorkspaceRegistration>,
    ) -> Result<Self, BackendStateError> {
        let mut workspaces = HashMap::new();
        for registration in registrations {
            if registration.workbench_persistence.is_some() {
                return Err(BackendStateError::Operation(
                    "persistent workbench requires BackendService::register_workspace".into(),
                ));
            }
            let workspace_id = registration.workspace_id.clone();
            let workspace = WorkspaceState::new(registration)?;
            if workspaces.insert(workspace_id, workspace).is_some() {
                return Err(BackendStateError::DuplicateWorkspace);
            }
        }
        Ok(Self {
            removing_worktrees: HashSet::new(),
            resources: Arc::new(crate::ResourceGuard::default()),
            active_operations: HashMap::new(),
            workspaces,
            connected_sessions: HashMap::new(),
            extension_publishers: HashSet::new(),
            terminal_outputs: None,
            next_document_id: 1,
            document_epoch: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
        })
    }

    /// 拡張イベントの発行・監視購読を許す拡張 ID を登録する。
    ///
    /// 対象は Host 起動時に検証済みの、導入済み・有効化済みの拡張だけ。
    pub fn with_extension_publishers(
        mut self,
        publishers: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.set_extension_publishers(publishers);
        self
    }

    /// Host の Terminal が観測した状態変化の受信口を設定する。
    ///
    /// Host の起動時に 1 度だけ渡す。受信口が無い Host は Terminal を持たない。
    pub fn set_terminal_outputs(
        &mut self,
        outputs: std::sync::mpsc::Receiver<sf_protocol::terminal::TerminalOutput>,
    ) {
        self.terminal_outputs = Some(outputs);
    }

    /// 拡張の extension.event を Workspace の event として publish する拡張 ID を登録する。
    pub fn set_extension_publishers(
        &mut self,
        publishers: impl IntoIterator<Item = impl Into<String>>,
    ) {
        self.extension_publishers = publishers.into_iter().map(Into::into).collect();
    }

    /// 拡張が発行する汎用イベントを Workspace の event として publish する。
    ///
    /// 購読 Session への配信は通常の event と同じく workspace 単位で行われる。
    /// extension_id が未登録なら拒否する。内容は解釈せず、そのまま
    /// `extension.event` として購読 Session へ配信する (#491)。
    pub(crate) fn publish_extension_event(
        &mut self,
        workspace_id: &WorkspaceId,
        extension_id: &str,
        topic: &str,
        payload: sf_protocol::wire::ExtensionEventPayload,
    ) -> Result<(Vec<PublishedEvent>, EventSequence), BackendStateError> {
        if !self.extension_publishers.contains(extension_id) {
            return Err(BackendStateError::UnknownExtension);
        }
        if topic.is_empty() || topic.len() > MAX_EXTENSION_TOPIC_BYTES {
            return Err(BackendStateError::InvalidExtensionEvent);
        }
        self.require_available_workspace(workspace_id)?;
        let workspace = self
            .workspaces
            .get_mut(workspace_id)
            .ok_or(BackendStateError::WorkspaceNotFound)?;
        let event = workspace.publish(EventBody::ExtensionEvent {
            workspace_id: workspace_id.clone(),
            extension_id: extension_id.to_owned(),
            topic: topic.to_owned(),
            payload,
        })?;
        let sequence = event.event.event_sequence;
        Ok((vec![event], sequence))
    }

    /// 拡張の監視購読の対象を検証し、初期 burst の連番の基準を返す。
    pub(crate) fn require_watch_target(
        &self,
        extension_id: &str,
        workspace_id: &WorkspaceId,
    ) -> Result<EventSequence, BackendStateError> {
        if !self.extension_publishers.contains(extension_id) {
            return Err(BackendStateError::UnknownExtension);
        }
        self.require_available_workspace(workspace_id)?;
        let workspace = self
            .workspaces
            .get(workspace_id)
            .ok_or(BackendStateError::WorkspaceNotFound)?;
        Ok(workspace.events.watermark())
    }

    pub(crate) fn dispatch(
        &mut self,
        session: &BackendSession,
        request: RequestEnvelope,
    ) -> DispatchOutcome {
        let request_id = request.request_id.clone();
        let result = self.dispatch_body(session, request.body);
        match result {
            Ok((body, events)) => DispatchOutcome {
                response: ResponseEnvelope { request_id, body },
                events,
            },
            Err(error) => DispatchOutcome {
                response: ResponseEnvelope {
                    request_id,
                    body: ResponseBody::Error(protocol_error(error)),
                },
                events: Vec::new(),
            },
        }
    }

    pub(crate) fn disconnect(&mut self, session_id: &SessionId) -> Vec<PublishedEvent> {
        self.release_session_workspace(session_id)
    }

    /// Session が Workspace から離れるときの attachment と購読を解除する。
    /// Session 自体の有効性は認証境界が所有する。
    pub(super) fn release_session_workspace(
        &mut self,
        session_id: &SessionId,
    ) -> Vec<PublishedEvent> {
        self.connected_sessions.remove(session_id);
        let mut published = Vec::new();
        for workspace in self.workspaces.values_mut() {
            workspace.view.unsubscribe(session_id);
            for document in workspace.documents.values_mut() {
                document.attached_sessions.remove(session_id);
            }
            for document_id in workspace.documents.release_owned_by(session_id) {
                if let Ok(event) = workspace.publish(EventBody::DocumentOwner {
                    document_id,
                    owner: None,
                }) {
                    published.push(event);
                }
            }
        }
        published
    }
}
