use super::*;

impl BackendService {
    pub fn subscribe(
        &self,
        session: BackendSession,
    ) -> Result<BackendEventReceiver, BackendServiceError> {
        let (respond, receive) = mpsc::sync_channel(1);
        self.inner
            .sender()?
            .send(Command::Subscribe { session, respond })
            .map_err(|_| BackendServiceError::Unavailable)?;
        receive
            .recv()
            .map_err(|_| BackendServiceError::Unavailable)?
            .map_err(BackendServiceError::State)
    }

    /// 拡張が発行する汎用イベントを Workspace へ publish する。拡張プロセスからの経路。
    ///
    /// 呼び出し元が実行中の拡張であることは呼び出し側が検証済みとし、ここでは
    /// extension_id が発行を許された拡張かだけを検証する。
    pub fn publish_extension_event(
        &self,
        workspace_id: WorkspaceId,
        extension_id: impl Into<String>,
        topic: impl Into<String>,
        payload: sf_protocol::wire::ExtensionEventPayload,
    ) -> Result<sf_protocol::wire::EventSequence, BackendServiceError> {
        let (respond, receive) = mpsc::sync_channel(1);
        self.inner
            .sender()?
            .send(Command::PublishExtensionEvent {
                workspace_id,
                extension_id: extension_id.into(),
                topic: topic.into(),
                payload,
                respond,
            })
            .map_err(|_| BackendServiceError::Unavailable)?;
        receive
            .recv()
            .map_err(|_| BackendServiceError::Unavailable)?
            .map_err(BackendServiceError::State)
    }

    /// 拡張の Workspace 監視購読を登録し、購読開始時の初期 burst を受け取る receiver を返す。
    ///
    /// 購読すると直ちに `workspace.changed` と `files.changed` が 1 回ずつ届く。
    /// 拡張プロセスの再起動後に購読し直せば、同じ burst で再同期できる。
    pub fn subscribe_extension_watch(
        &self,
        extension_id: impl Into<String>,
        workspace_id: WorkspaceId,
    ) -> Result<BackendEventReceiver, BackendServiceError> {
        let (respond, receive) = mpsc::sync_channel(1);
        self.inner
            .sender()?
            .send(Command::ExtensionWatchSubscribe {
                extension_id: extension_id.into(),
                workspace_id,
                respond,
            })
            .map_err(|_| BackendServiceError::Unavailable)?;
        receive
            .recv()
            .map_err(|_| BackendServiceError::Unavailable)?
            .map_err(BackendServiceError::State)
    }

    /// 拡張の監視購読を解除する。未購読でも成功として扱う（冪等）。
    pub fn unsubscribe_extension_watch(
        &self,
        extension_id: &str,
    ) -> Result<(), BackendServiceError> {
        let (respond, receive) = mpsc::sync_channel(1);
        self.inner
            .sender()?
            .send(Command::ExtensionWatchUnsubscribe {
                extension_id: extension_id.to_owned(),
                respond,
            })
            .map_err(|_| BackendServiceError::Unavailable)?;
        receive
            .recv()
            .map_err(|_| BackendServiceError::Unavailable)?
            .map_err(BackendServiceError::State)
    }

    pub fn dispatch_with_subscription(
        &self,
        session: BackendSession,
        request: RequestEnvelope,
        sink: Arc<dyn BackendEventSink>,
    ) -> Result<ResponseEnvelope, BackendServiceError> {
        if matches!(
            request.body,
            sf_protocol::wire::RequestBody::WorkspaceExecute(_)
                | sf_protocol::wire::RequestBody::WorkspaceSearch(_)
                | sf_protocol::wire::RequestBody::WorkbenchPut(_)
        ) {
            return self.dispatch(session, request);
        }
        let (respond, receive) = mpsc::sync_channel(1);
        self.inner
            .sender()?
            .send(Command::DispatchWithSubscription {
                session,
                request,
                sink,
                respond,
            })
            .map_err(|_| BackendServiceError::Unavailable)?;
        receive.recv().map_err(|_| BackendServiceError::Unavailable)
    }

    pub fn disconnect(&self, session_id: SessionId) -> Result<(), BackendServiceError> {
        if let Ok(searches) = self.inner.searches.lock() {
            for search in searches.values() {
                if search.session_id == session_id {
                    search.cancelled.store(true, Ordering::Relaxed);
                }
            }
        }
        self.inner
            .sender()?
            .send(Command::Disconnect(session_id))
            .map_err(|_| BackendServiceError::Unavailable)
    }
}
