impl SessionViewHandle {
    /// Desktop: 購読 session を包むハンドルを作る。
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(sync: std::sync::Arc<SessionViewSync>) -> Self {
        Self {
            inner: SessionViewHandleInner::Native(sync),
        }
    }

    /// Web: 接続側の watch を包むハンドルを作る。
    #[cfg(target_arch = "wasm32")]
    pub fn new(watch: SessionViewWatch) -> Self {
        Self {
            inner: SessionViewHandleInner::Web(watch),
        }
    }

    /// 共有状態を読む watch。適用可否の判定はこれ経由で行う。
    pub fn watch(&self) -> &SessionViewWatch {
        match &self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            SessionViewHandleInner::Native(sync) => sync.watch(),
            #[cfg(target_arch = "wasm32")]
            SessionViewHandleInner::Web(watch) => watch,
        }
    }

    /// Workspace を開いたときに購読を開始する。同じ Workspace なら何もしない。
    pub fn open(&self, workspace: &WorkspaceId) -> Result<(), String> {
        match &self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            SessionViewHandleInner::Native(sync) => sync.open(workspace),
            #[cfg(target_arch = "wasm32")]
            SessionViewHandleInner::Web(_) => {
                // Web は接続層に snapshot の取り直しを要求する。応答は watch を
                // 経由して届く。購読の完了前は送信しない（is_synced で判定）。
                let _ = workspace;
                crate::client_state::web_host::resync_session_view();
                Ok(())
            }
        }
    }

    /// Workspace を閉じたときや終了時に購読を解除する。
    pub fn close(&self) {
        match &self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            SessionViewHandleInner::Native(sync) => sync.close(),
            #[cfg(target_arch = "wasm32")]
            SessionViewHandleInner::Web(_) => crate::client_state::web_host::close_session_view(),
        }
    }

    /// スリープ復帰などで snapshot を取り直して再同期する。
    pub fn resync(&self) -> Result<(), String> {
        match &self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            SessionViewHandleInner::Native(sync) => sync.resync().map(|_| ()),
            #[cfg(target_arch = "wasm32")]
            SessionViewHandleInner::Web(_) => {
                // snapshot の反映は event pump から通知される。ここでは要求だけ出す。
                crate::client_state::web_host::resync_session_view();
                Ok(())
            }
        }
    }

    /// 現在のタブ構成を共有へ送る。
    ///
    /// 送信する形への変換は platform ごとに内側で選ぶ。Desktop は cursor 等を含む view を
    /// 送り、Web はタブ構成とアクティブ文書だけを送る（document_id はこの Client の複製
    /// キーで他 Client と対応しないため送らない）。
    pub fn publish_snapshot(&self, snapshot: &WorkspaceViewState) -> Result<(), String> {
        match &self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            SessionViewHandleInner::Native(sync) => {
                let view = snapshot
                    .to_shared_view()
                    .map_err(|error| error.to_string())?;
                sync.publish(view).map(|_| ())
            }
            #[cfg(target_arch = "wasm32")]
            SessionViewHandleInner::Web(_) => {
                let view = snapshot
                    .to_shared_tabs()
                    .map_err(|error| error.to_string())?;
                if crate::client_state::web_host::publish_session_view(view) {
                    Ok(())
                } else {
                    Err("Workspace view を共有できません".to_owned())
                }
            }
        }
    }

    /// 接続時に取得した Host の Workbench から UI へ復元するレイアウト。
    /// Desktop は起動時の別経路で復元するため `None`。
    pub fn restore_view() -> Option<sf_protocol::workbench::ConversationViewState> {
        #[cfg(target_arch = "wasm32")]
        {
            crate::client_state::web_host::restore_view()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::future::FutureExt;
    use std::time::Duration;

    fn sample_view() -> sf_protocol::workbench::WorkspaceView {
        sf_protocol::workbench::WorkspaceView {
            open_documents: vec![],
            active_path: None,
            active_document_id: Some(sf_protocol::editor_core::DocumentId::new("doc-a")),
        }
    }

    /// `next` の結果を executor 無しで取り出す。未準備なら短く待ってリトライする。
    fn recv_event(notifications: &mut SyncNotifications) -> Option<SyncEvent> {
        for _ in 0..200 {
            if let Some(event) = notifications.next().now_or_never().flatten() {
                return Some(event);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_port_forwards_session_view_then_workbench_in_order() {
        let session_view = SessionViewWatch::new();
        let workbench = WorkbenchWatch::new();
        let mut notifications =
            SyncNotifications::from_watches(Some(session_view.clone()), Some(workbench.clone()))
                .expect("通知源があるのに port が作れません");

        let workspace = WorkspaceId::new("workspace");
        session_view.publish(workspace, 1, sample_view());
        assert_eq!(
            recv_event(&mut notifications),
            Some(SyncEvent::SessionView),
            "session view の通知が最初に届きません"
        );

        workbench.publish(2, sf_protocol::workbench::ConversationViewState::default());
        assert_eq!(
            recv_event(&mut notifications),
            Some(SyncEvent::Workbench),
            "workbench の通知が session view の後に届きません"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_port_is_none_without_any_source() {
        assert!(SyncNotifications::from_watches(None, None).is_none());
    }

    /// Web 側の merge は unbounded stream の組み合わせなので、native の test でも検証する。
    #[test]
    fn merged_streams_yield_one_event_per_source() {
        let (session_sender, session_receiver) = channel::unbounded();
        let (workbench_sender, workbench_receiver) = channel::unbounded();
        let (document_sender, document_receiver) = channel::unbounded();
        let mut events = merge_streams(
            Some(session_receiver),
            Some(workbench_receiver),
            Some(document_receiver),
        )
        .expect("通知源があるのに stream が作れません");

        let recv = |events: &mut Pin<Box<dyn Stream<Item = SyncEvent> + Send>>| {
            for _ in 0..200 {
                if let Some(event) = events.next().now_or_never().flatten() {
                    return Some(event);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            None
        };

        session_sender.unbounded_send(()).unwrap();
        assert_eq!(recv(&mut events), Some(SyncEvent::SessionView));
        workbench_sender.unbounded_send(()).unwrap();
        assert_eq!(recv(&mut events), Some(SyncEvent::Workbench));
        document_sender.unbounded_send(()).unwrap();
        assert_eq!(recv(&mut events), Some(SyncEvent::Documents));

        assert!(merge_streams(None, None, None).is_none());
    }
}
