use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ext_git_contract::GitConnection as _;
use sf_protocol::wire::{EventEnvelope, EventSequence, WorkspaceId};

use super::*;

struct FakeHost {
    calls: Mutex<Vec<(String, String)>>,
    events: Mutex<VecDeque<EventEnvelope>>,
    /// `git.v1.worktree` が返す Worktree の状態。
    worktree_state: Mutex<&'static str>,
    host_paths: AtomicBool,
}

impl FakeHost {
    fn new(events: Vec<EventEnvelope>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            events: Mutex::new(events.into()),
            worktree_state: Mutex::new("active"),
            host_paths: AtomicBool::new(true),
        }
    }
}

/// 拡張が返す WorktreeSnapshot。Client は TaskWorktree ではなくこちらを読む。
fn worktree_json() -> serde_json::Value {
    serde_json::json!({
        "workspace_id": "workspace-1",
        "worktree_id": "task-1",
        "base_commit": "abc",
        "state": "active",
        "conflict": null,
    })
}

/// 拡張が返す TaskWorktree（作業ディレクトリの解決結果）。
fn task_worktree_json(state: &str) -> serde_json::Value {
    serde_json::json!({
        "task_id": "task-1",
        "repository_root": "repo",
        "path": "repo/.snowfairy/worktrees/task-1",
        "base_commit": "abc",
        "state": state,
        "conflict": null,
    })
}

impl sf_workspace::client_state::ExtensionDispatch for FakeHost {
    fn dispatch(
        &self,
        _: &sf_protocol::editor_core::WorkspaceId,
        _: &str,
        operation: &str,
        payload: String,
    ) -> Result<String, sf_workspace::client_state::ExtensionDispatchError> {
        self.calls
            .lock()
            .unwrap()
            .push((operation.to_owned(), payload));
        let result = match operation {
            OP_REPOSITORIES => {
                serde_json::json!({"repositories": [{"id": "root", "path": null}]})
            }
            OP_STATUS => serde_json::json!({"snapshot": {
                "workspace_id": "workspace-1",
                "worktree_id": null,
                "revision": 1,
                "branch": "main",
                "head": "abc",
                "files": [],
            }}),
            OP_WORKTREES => serde_json::json!({"worktrees": [worktree_json()]}),
            OP_WORKTREE => serde_json::json!({
                "worktree": task_worktree_json(&self.worktree_state.lock().unwrap()),
            }),
            OP_CREATE_WORKTREE | OP_IMPORT_FILE | OP_DISCARD_WORKTREE => {
                serde_json::json!({"worktree": worktree_json()})
            }
            _ => serde_json::json!({}),
        };
        Ok(result.to_string())
    }

    fn allows_host_paths(&self) -> bool {
        self.host_paths.load(Ordering::SeqCst)
    }

    fn subscribe(
        &self,
        _: &sf_protocol::editor_core::WorkspaceId,
        _: &str,
    ) -> Result<Box<dyn sf_workspace::client_state::ExtensionEventStream>, String> {
        Ok(Box::new(FakeStream {
            events: std::mem::take(&mut *self.events.lock().unwrap()),
        }))
    }
}

struct FakeStream {
    events: VecDeque<EventEnvelope>,
}

impl sf_workspace::client_state::ExtensionEventStream for FakeStream {
    fn recv_timeout(&mut self, _: Duration) -> Result<Option<EventEnvelope>, String> {
        Ok(self.events.pop_front())
    }
}

fn event(sequence: u64, workspace: &WorkspaceId, topic: &str) -> EventEnvelope {
    EventEnvelope {
        event_sequence: EventSequence::new(sequence),
        body: sf_protocol::wire::EventBody::ExtensionEvent {
            workspace_id: workspace.clone(),
            extension_id: "snowfairy.git".into(),
            topic: topic.into(),
            payload: sf_protocol::wire::ExtensionEventPayload::try_new(serde_json::json!({
                "repository_id": "root",
                "status": {
                    "workspace_id": "workspace-1",
                    "worktree_id": null,
                    "revision": 1,
                    "branch": "main",
                    "head": "abc",
                    "files": [],
                },
            }))
            .unwrap(),
        },
    }
}

#[test]
fn operations_send_only_relative_fields_and_parse_results() {
    let workspace = sf_protocol::editor_core::WorkspaceId::new("workspace-1");
    let host = Arc::new(FakeHost::new(Vec::new()));
    let git = ExtensionGit::new("snowfairy.git", host.clone());
    assert_eq!(git.repositories(&workspace).unwrap().len(), 1);
    let status = git
        .status(&workspace, Some(&TaskId::new("task-1")))
        .unwrap();
    assert_eq!(status.branch, "main");
    let calls = host.calls.lock().unwrap();
    assert_eq!(calls[0].0, OP_REPOSITORIES);
    assert_eq!(calls[0].1, "{}");
    assert_eq!(calls[1].0, OP_STATUS);
    assert!(calls[1].1.contains("task-1"));
    assert!(!calls[1].1.contains("root"));
}

#[test]
fn worktree_operations_parse_client_snapshots() {
    let workspace = sf_protocol::editor_core::WorkspaceId::new("workspace-1");
    let host = Arc::new(FakeHost::new(Vec::new()));
    let git = ExtensionGit::new("snowfairy.git", host.clone());
    let listed = git.worktrees(&workspace).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].worktree_id, TaskId::new("task-1"));
    assert_eq!(
        git.create_worktree(&workspace).unwrap().worktree_id,
        TaskId::new("task-1")
    );
    assert_eq!(
        git.import_file(&workspace, &TaskId::new("task-1"), "note.txt")
            .unwrap()
            .worktree_id,
        TaskId::new("task-1")
    );
    assert_eq!(
        git.discard_worktree(&workspace, &TaskId::new("task-1"))
            .unwrap()
            .worktree_id,
        TaskId::new("task-1")
    );
    // create/import/discard の payload に Host の root は含めない。
    let calls = host.calls.lock().unwrap();
    for (operation, payload) in calls.iter() {
        if matches!(
            operation.as_str(),
            OP_WORKTREES | OP_CREATE_WORKTREE | OP_IMPORT_FILE | OP_DISCARD_WORKTREE
        ) {
            assert!(!payload.contains("root"), "{operation}: {payload}");
        }
    }
}

#[test]
fn worktree_port_reports_unsupported_host_paths_and_discarded_worktrees() {
    let workspace = sf_protocol::editor_core::WorkspaceId::new("workspace-1");
    let task = TaskId::new("task-1");
    let host = Arc::new(FakeHost::new(Vec::new()));
    let session =
        crate::GitSession::new(Arc::new(ExtensionGit::new("snowfairy.git", host.clone())));
    let port = session.worktree_environments();

    // 絶対 path を返せない接続（Remote）では、切替の失敗を空の path で隠さない。
    host.host_paths.store(false, Ordering::SeqCst);
    assert_eq!(
        port.open_worktree(&workspace, &task).unwrap_err(),
        "Worktreeの作業環境切替に対応していません"
    );

    host.host_paths.store(true, Ordering::SeqCst);
    *host.worktree_state.lock().unwrap() = "discarded";
    assert_eq!(
        port.open_worktree(&workspace, &task).unwrap_err(),
        "Worktreeは削除されています"
    );

    *host.worktree_state.lock().unwrap() = "active";
    assert_eq!(
        port.open_worktree(&workspace, &task).unwrap(),
        PathBuf::from("repo/.snowfairy/worktrees/task-1")
    );

    port.discard_worktree(&workspace, &task).unwrap();
}

#[test]
fn subscription_detects_gaps_and_ignores_stale_events() {
    let workspace = sf_protocol::editor_core::WorkspaceId::new("workspace-1");
    let api_workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let host = FakeHost::new(vec![
        event(1, &api_workspace, TOPIC_STATUS_CHANGED),
        event(3, &api_workspace, TOPIC_STATUS_CHANGED),
    ]);
    let git = ExtensionGit::new("snowfairy.git", Arc::new(host));
    let mut subscription = git.subscribe(&workspace).unwrap();
    assert!(matches!(
        ext_git_contract::GitSubscription::recv_timeout(&mut *subscription, Duration::from_millis(1))
            .unwrap(),
        Some(ext_git_contract::GitUpdate::Snapshot(items)) if items.is_empty()
    ));
    assert!(matches!(
        ext_git_contract::GitSubscription::recv_timeout(
            &mut *subscription,
            Duration::from_millis(1)
        )
        .unwrap(),
        Some(ext_git_contract::GitUpdate::Changed(_))
    ));
    assert!(
        ext_git_contract::GitSubscription::recv_timeout(
            &mut *subscription,
            Duration::from_millis(1)
        )
        .is_err()
    );
}
