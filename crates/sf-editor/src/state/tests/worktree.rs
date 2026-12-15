//! Worktree の作業環境切替と破棄の順序。
//!
//! 拡張が提供する `WorktreeEnvironments` は、ここでは path を返すだけの stub に置き換える。
//! 検証対象は会話状態の不変条件（退避・復元・保存の順序）で、Git の解釈は拡張側の
//! 単体テストが受け持つ。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use sf_protocol::ids::{ConversationId, ProjectId, TaskId};

use super::*;

/// Worktree ID から path を返すだけの薄い port。
struct StubWorktrees {
    roots: Vec<(TaskId, PathBuf)>,
    discarded: Mutex<Vec<TaskId>>,
    refusal: Mutex<Option<String>>,
}

impl StubWorktrees {
    fn new(roots: Vec<(TaskId, PathBuf)>) -> Self {
        Self {
            roots,
            discarded: Mutex::new(Vec::new()),
            refusal: Mutex::new(None),
        }
    }

    fn refuse(&self, reason: &str) {
        *self.refusal.lock().unwrap() = Some(reason.to_owned());
    }

    fn discarded(&self) -> Vec<TaskId> {
        self.discarded.lock().unwrap().clone()
    }
}

impl WorktreeEnvironments for StubWorktrees {
    fn open_worktree(&self, _: &WorkspaceId, worktree: &TaskId) -> Result<PathBuf, String> {
        self.roots
            .iter()
            .find(|(id, _)| id == worktree)
            .map(|(_, path)| path.clone())
            .ok_or_else(|| "Worktreeがありません".to_owned())
    }

    fn discard_worktree(&self, _: &WorkspaceId, worktree: &TaskId) -> Result<(), String> {
        if let Some(reason) = self.refusal.lock().unwrap().clone() {
            return Err(reason);
        }
        self.discarded.lock().unwrap().push(worktree.clone());
        Ok(())
    }
}

/// 保存だけを失敗させられる Repository。
#[derive(Default)]
struct SwitchableStore {
    inner: MemoryConversationState,
    fail: AtomicBool,
}

impl ConversationRepository for SwitchableStore {
    fn load(&self) -> Result<ConversationState, WorkspaceError> {
        self.inner.load()
    }

    fn save(
        &self,
        expected: &ConversationState,
        projects: &[Project],
        records: &[ConversationRecord],
        active: &ConversationId,
    ) -> Result<(), WorkspaceError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(WorkspaceError::new("injected save failure"));
        }
        self.inner.save(expected, projects, records, active)
    }
}

include!("worktree_switch_tests.rs");
