//! v2 拡張の宣言パネルを Desktop / Web で共有する Session。
//!
//! 描画は共通の `PanelUi` 描画器が行い、ここは接続の保持と操作の往復だけを持つ。
//! 拡張が提供する作業環境 (`sf.environment.*`) もここから解決する。

use std::path::PathBuf;
use std::sync::Arc;

use sf_protocol::extension_ui::{
    ENVIRONMENT_DISCARD_METHOD, ENVIRONMENT_RESOLVE_METHOD, HostPanel, PanelsActionOutcome,
    PanelsConnection, PanelsError, PanelsErrorKind, PanelsFuture, ResolvedEnvironment, UiAction,
    UiActionEvent, UiItemKey, UiNodeId,
};
use sf_protocol::ids::{TaskId, WorkspaceId};

use super::WorktreeEnvironments;

/// 宣言パネルの接続。接続の寿命は呼び出し側が持つ。
#[derive(Clone)]
pub struct PanelsSession {
    connection: Arc<dyn PanelsConnection>,
}

impl PanelsSession {
    pub fn new(connection: Arc<dyn PanelsConnection>) -> Self {
        Self { connection }
    }

    /// 接続が無い target 用。
    pub fn unavailable() -> Self {
        Self::new(Arc::new(UnavailableConnection))
    }

    /// 接続中の拡張の宣言をすべて取る。
    pub fn list(&self, workspace: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>> {
        self.connection.list(workspace)
    }

    /// パネル操作を送る。確認が必要な場合は `NeedsConfirmation` が返る。
    pub fn act(
        &self,
        workspace: Option<&WorkspaceId>,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> PanelsFuture<PanelsActionOutcome> {
        self.connection
            .action(workspace, extension_id, event, confirmed)
    }

    /// 拡張が返した作業環境の ID を、提供元を含む Client 側の ID にする。
    pub fn environment_id(extension_id: &str, id: &str) -> TaskId {
        TaskId::new(format!("{extension_id}/{id}"))
    }

    /// 作業環境の提供元を順に試し、result を `T` として読む。提供元を持たない ID は接続中の拡張に問い合わせる。
    fn environment<T: serde::de::DeserializeOwned>(
        &self,
        workspace: &WorkspaceId,
        environment: &TaskId,
        method: &str,
    ) -> Result<T, String> {
        let (owners, id) = match environment.as_str().split_once('/') {
            Some((extension_id, id)) => (vec![extension_id.to_owned()], id),
            None => {
                let mut owners: Vec<_> = wait(self.list(Some(workspace)))
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .map(|panel| panel.extension_id)
                    .collect();
                owners.dedup();
                (owners, environment.as_str())
            }
        };
        let mut failure = "作業環境を提供する拡張がありません".to_owned();
        for owner in owners {
            let event = UiActionEvent {
                node: UiNodeId::new(method),
                action: UiAction::new(method),
                item: Some(UiItemKey::new(id)),
                value: None,
            };
            match wait(self.act(Some(workspace), &owner, &event, true)) {
                Ok(PanelsActionOutcome::Called(value)) => {
                    return serde_json::from_value(value)
                        .map_err(|error| format!("作業環境の応答が不正です: {error}"));
                }
                Ok(PanelsActionOutcome::NeedsConfirmation) => {
                    failure = "作業環境の操作が受け付けられませんでした".to_owned();
                }
                Err(error) => failure = error.to_string(),
            }
        }
        Err(failure)
    }
}

impl WorktreeEnvironments for PanelsSession {
    fn open_worktree(&self, workspace: &WorkspaceId, worktree: &TaskId) -> Result<PathBuf, String> {
        self.environment::<ResolvedEnvironment>(workspace, worktree, ENVIRONMENT_RESOLVE_METHOD)
            .map(|resolved| resolved.path)
    }

    fn discard_worktree(&self, workspace: &WorkspaceId, worktree: &TaskId) -> Result<(), String> {
        self.environment::<serde::de::IgnoredAny>(workspace, worktree, ENVIRONMENT_DISCARD_METHOD)
            .map(drop)
    }
}

/// 同期の呼び出し口から応答を待つ。Desktop の worker thread でだけ呼ぶ。
#[cfg(not(target_family = "wasm"))]
fn wait<T>(mut future: PanelsFuture<T>) -> Result<T, PanelsError> {
    use std::task::{Context, Poll, Wake, Waker};

    struct Unpark(std::thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::park(),
        }
    }
}

/// ブラウザーは応答を同期で待てないため、即時に終わらない要求は断る。
#[cfg(target_family = "wasm")]
fn wait<T>(mut future: PanelsFuture<T>) -> Result<T, PanelsError> {
    use std::task::{Context, Poll, Waker};

    let mut context = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut context) {
        Poll::Ready(output) => output,
        Poll::Pending => Err(PanelsError::new(
            PanelsErrorKind::Unavailable,
            "作業環境の切り替えは Desktop 版で行ってください",
        )),
    }
}

struct UnavailableConnection;

impl PanelsConnection for UnavailableConnection {
    fn list(&self, _workspace: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn action(
        &self,
        _workspace: Option<&WorkspaceId>,
        _extension_id: &str,
        _event: &UiActionEvent,
        _confirmed: bool,
    ) -> PanelsFuture<PanelsActionOutcome> {
        Box::pin(async {
            Err(PanelsError::new(
                PanelsErrorKind::NotOwned,
                "panels are unavailable for this connection",
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// (提供元, メソッド, item, confirmed)
    type Call = (String, String, Option<String>, bool);

    #[derive(Default)]
    struct Fixture {
        actions: Mutex<Vec<Call>>,
    }

    impl PanelsConnection for Fixture {
        fn list(&self, _workspace: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn action(
            &self,
            _workspace: Option<&WorkspaceId>,
            extension_id: &str,
            event: &UiActionEvent,
            confirmed: bool,
        ) -> PanelsFuture<PanelsActionOutcome> {
            self.actions.lock().unwrap().push((
                extension_id.to_owned(),
                event.action.as_str().to_owned(),
                event.item.as_ref().map(|item| item.as_str().to_owned()),
                confirmed,
            ));
            Box::pin(async {
                Ok(PanelsActionOutcome::Called(
                    serde_json::json!({ "path": "/repo/tree" }),
                ))
            })
        }
    }

    #[test]
    fn environments_are_resolved_and_discarded_through_their_owner() {
        let fixture = Arc::new(Fixture::default());
        let session = PanelsSession::new(fixture.clone());
        let workspace = WorkspaceId::new("workspace-1");
        let id = PanelsSession::environment_id("dev.example.git", "tree-1");

        let path = session.open_worktree(&workspace, &id).unwrap();
        session.discard_worktree(&workspace, &id).unwrap();

        assert_eq!(path, PathBuf::from("/repo/tree"));
        assert_eq!(
            *fixture.actions.lock().unwrap(),
            vec![
                (
                    "dev.example.git".to_owned(),
                    ENVIRONMENT_RESOLVE_METHOD.to_owned(),
                    Some("tree-1".to_owned()),
                    true
                ),
                (
                    "dev.example.git".to_owned(),
                    ENVIRONMENT_DISCARD_METHOD.to_owned(),
                    Some("tree-1".to_owned()),
                    true
                ),
            ]
        );
    }

    #[test]
    fn an_unavailable_connection_offers_no_environment() {
        let session = PanelsSession::unavailable();
        let workspace = WorkspaceId::new("workspace-1");
        assert!(
            session
                .open_worktree(&workspace, &TaskId::new("tree-1"))
                .is_err()
        );
    }
}
