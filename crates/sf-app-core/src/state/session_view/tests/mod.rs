use super::*;
use sf_protocol::ids::WorkspaceId;
use sf_protocol::workbench::{
    SessionViewConnection, SessionViewEvent, SessionViewEvents, SessionViewSnapshot, WorkspaceView,
};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// 1 つの Workspace の view を保持する、Host 相当の共有先。
struct SharedView {
    state: Mutex<SharedState>,
}

struct SharedState {
    revision: u64,
    view: Option<WorkspaceView>,
    listeners: Vec<mpsc::Sender<SessionViewEvent>>,
    subscribed: usize,
    fail_update: bool,
    /// 更新の応答より先に echo を配る Host を模す。
    echo_before_return: bool,
}
impl SharedView {
    fn new() -> Self {
        Self {
            state: Mutex::new(SharedState {
                revision: 0,
                view: None,
                listeners: Vec::new(),
                subscribed: 0,
                fail_update: false,
                echo_before_return: false,
            }),
        }
    }

    fn view(active: &str) -> WorkspaceView {
        WorkspaceView {
            open_documents: vec![sf_protocol::workbench::WorkspaceDocumentView {
                document_id: Some(sf_protocol::ids::DocumentId::new(active)),
                path: Some(
                    sf_protocol::workspace::WorkspaceRelativePath::parse("src/main.rs").unwrap(),
                ),
                ..Default::default()
            }],
            active_path: Some(
                sf_protocol::workspace::WorkspaceRelativePath::parse("src/main.rs").unwrap(),
            ),
            active_document_id: Some(sf_protocol::ids::DocumentId::new(active)),
        }
    }

    fn revision(&self) -> u64 {
        self.state.lock().unwrap().revision
    }

    fn set_fail_update(&self, fail: bool) {
        self.state.lock().unwrap().fail_update = fail;
    }

    /// 更新の応答より先に echo を配る Host を模す。
    fn echo_before_return(&self) {
        self.state.lock().unwrap().echo_before_return = true;
    }

    /// Host の再起動を模す。購読は切れ、共有 view の revision は 1 から振り直す。
    ///
    /// 既存の listener を落とすことで、購読 thread は切断を検知して再購読へ移る。
    fn restart_with(&self, view: &str) {
        let mut state = self.state.lock().unwrap();
        state.listeners.clear();
        state.revision = 1;
        state.view = Some(Self::view(view));
        state.subscribed = 0;
    }
}

impl SessionViewConnection for SharedView {
    fn subscribe(&self, _: &WorkspaceId) -> Result<SessionViewSnapshot, String> {
        let mut state = self.state.lock().unwrap();
        state.subscribed += 1;
        Ok(SessionViewSnapshot {
            revision: state.revision,
            view: state.view.clone(),
        })
    }

    fn unsubscribe(&self, _: &WorkspaceId) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        state.subscribed = state.subscribed.saturating_sub(1);
        // 実際の Host でも購読解除後も接続中の Session へ event は届く。
        // 適用可否は client 側が購読状態で判断する。
        Ok(())
    }

    fn update(&self, _: &WorkspaceId, view: WorkspaceView) -> Result<u64, String> {
        let mut state = self.state.lock().unwrap();
        if state.fail_update {
            return Err("offline".into());
        }
        state.revision += 1;
        state.view = Some(view.clone());
        let revision = state.revision;
        let event = SessionViewEvent {
            revision,
            view: Some(view),
        };
        state
            .listeners
            .retain(|listener| listener.send(event.clone()).is_ok());
        // echo を配ってから応答を返す Host を模す。
        let echo_before_return = state.echo_before_return;
        drop(state);
        if echo_before_return {
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(revision)
    }

    fn events(&self, _: &WorkspaceId) -> Result<Box<dyn SessionViewEvents>, String> {
        let (sender, receiver) = mpsc::channel();
        self.state.lock().unwrap().listeners.push(sender);
        Ok(Box::new(SharedEvents { receiver }))
    }
}

struct SharedEvents {
    receiver: mpsc::Receiver<SessionViewEvent>,
}

impl SessionViewEvents for SharedEvents {
    fn next(&mut self, timeout: Duration) -> Result<Option<SessionViewEvent>, String> {
        match self.receiver.recv_timeout(timeout) {
            Ok(event) => Ok(Some(event)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err("closed".into()),
        }
    }
}

mod session_view_sync_tests;
