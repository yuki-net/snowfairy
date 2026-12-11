//! Client が保持する Git の状態と操作。

use std::sync::Arc;

use ext_git_contract::GitError;
use sf_protocol::editor_core::{TaskId, WorkspaceId};

mod refresh;
mod updates;

/// `WorktreeEnvironments` を Git 接続へ橋渡しする拡張内部の adapter。
struct WorktreeAdapter(Arc<dyn ext_git_contract::GitConnection>);

impl sf_workspace::client_state::WorktreeEnvironments for WorktreeAdapter {
    fn open_worktree(
        &self,
        workspace: &WorkspaceId,
        worktree: &TaskId,
    ) -> Result<std::path::PathBuf, String> {
        self.0
            .open_worktree(workspace, worktree)
            .map_err(|error| error.to_string())
    }

    fn discard_worktree(&self, workspace: &WorkspaceId, worktree: &TaskId) -> Result<(), String> {
        self.0
            .discard_worktree(workspace, worktree)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

pub struct GitSession {
    backend: Arc<dyn ext_git_contract::GitConnection>,
    workspace_id: Option<WorkspaceId>,
    status: Option<ext_git_contract::GitSnapshot>,
    repositories: Vec<ext_git_contract::GitRepositorySnapshot>,
    repository_statuses: Vec<(
        ext_git_contract::GitRepositorySnapshot,
        ext_git_contract::GitSnapshot,
    )>,
    repository_errors: Vec<(ext_git_contract::GitRepositorySnapshot, GitError)>,
    last_refresh_error: Option<GitError>,
    worktrees: Vec<ext_git_contract::WorktreeSnapshot>,
    worktree_statuses: Vec<(TaskId, ext_git_contract::GitSnapshot)>,
    worktree_refreshed: Option<web_time::Instant>,
    selected_diff: Option<ext_git_contract::GitDiffSnapshot>,
    inspection: Option<GitDiffSelection>,
    action_output: String,
    stash_refs: Vec<(u32, String)>,
}

#[derive(Clone)]
pub struct GitDiffSelection {
    pub worktree: Option<TaskId>,
    pub repository_id: Option<String>,
    pub path: String,
    pub staged: bool,
}

impl GitSession {
    pub fn new(backend: Arc<dyn ext_git_contract::GitConnection>) -> Self {
        Self {
            backend,
            workspace_id: None,
            status: None,
            repositories: Vec::new(),
            repository_statuses: Vec::new(),
            repository_errors: Vec::new(),
            last_refresh_error: None,
            worktrees: Vec::new(),
            worktree_statuses: Vec::new(),
            worktree_refreshed: None,
            selected_diff: None,
            inspection: None,
            action_output: String::new(),
            stash_refs: Vec::new(),
        }
    }

    pub fn status(&self) -> Option<&ext_git_contract::GitSnapshot> {
        self.status.as_ref()
    }
    pub fn repository_statuses(
        &self,
    ) -> &[(
        ext_git_contract::GitRepositorySnapshot,
        ext_git_contract::GitSnapshot,
    )] {
        &self.repository_statuses
    }
    pub fn repository_errors(&self) -> &[(ext_git_contract::GitRepositorySnapshot, GitError)] {
        &self.repository_errors
    }
    pub fn last_refresh_error(&self) -> Option<&GitError> {
        self.last_refresh_error.as_ref()
    }
    pub fn worktrees(&self) -> &[ext_git_contract::WorktreeSnapshot] {
        &self.worktrees
    }
    pub fn selected_diff(&self) -> Option<&ext_git_contract::GitDiffSnapshot> {
        self.selected_diff.as_ref()
    }
    pub fn worktree_statuses(&self) -> &[(TaskId, ext_git_contract::GitSnapshot)] {
        &self.worktree_statuses
    }

    pub fn select_diff(&mut self, path: &str) -> Result<(), GitError> {
        self.selected_diff = Some(self.backend.diff(self.workspace()?, None, path)?);
        Ok(())
    }

    pub fn select_worktree_diff(&mut self, worktree: &TaskId, path: &str) -> Result<(), GitError> {
        self.selected_diff = Some(self.backend.diff(self.workspace()?, Some(worktree), path)?);
        Ok(())
    }

    pub fn import_file(&mut self, worktree: &TaskId, path: &str) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        self.backend.import_file(&workspace, worktree, path)?;
        self.worktree_refreshed = None;
        self.refresh(&workspace)?;
        Ok(())
    }

    pub fn discard_worktree(&mut self, worktree: &TaskId) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        self.backend.discard_worktree(&workspace, worktree)?;
        self.worktree_refreshed = None;
        self.refresh(&workspace)?;
        Ok(())
    }

    pub fn backend(&self) -> Arc<dyn ext_git_contract::GitConnection> {
        self.backend.clone()
    }

    /// 会話の作業環境切替と破棄に使う port。Git の型を本体へ出さない。
    pub fn worktree_environments(
        &self,
    ) -> Arc<dyn sf_workspace::client_state::WorktreeEnvironments> {
        Arc::new(WorktreeAdapter(self.backend.clone()))
    }

    pub fn clear_inspection(&mut self) {
        self.selected_diff = None;
        self.inspection = None;
        self.action_output.clear();
        self.stash_refs.clear();
    }
    pub fn inspection(&self) -> Option<&GitDiffSelection> {
        self.inspection.as_ref()
    }
    pub fn action_output(&self) -> &str {
        &self.action_output
    }
    pub fn stash_refs(&self) -> &[(u32, String)] {
        &self.stash_refs
    }
    pub fn create_worktree(&mut self) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        self.backend.create_worktree(&workspace)?;
        self.worktree_refreshed = None;
        self.refresh(&workspace)?;
        Ok(())
    }
    pub fn execute_repository_action(
        &mut self,
        repository_id: &str,
        request: ext_git_contract::GitActionRequest,
    ) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        let action = request.action.clone();
        let result = self
            .backend
            .repository_action(&workspace, repository_id, request);
        if action.is_mutation() {
            self.worktree_refreshed = None;
        }
        if let Ok(value) = &result {
            self.clear_inspection();
            self.stash_refs = value
                .stashes
                .iter()
                .map(|stash| (stash.index, stash.oid.clone()))
                .collect();
            if let ext_git_contract::GitAction::Diff { path, staged } = action {
                self.inspection = Some(GitDiffSelection {
                    worktree: None,
                    repository_id: Some(repository_id.to_owned()),
                    path,
                    staged,
                });
                self.selected_diff = value.diff.clone();
            } else {
                self.action_output = value.output.clone();
            }
        }
        let refreshed = self.refresh(&workspace);
        result?;
        self.last_refresh_error = refreshed.err();
        Ok(())
    }

    pub fn execute_action(
        &mut self,
        worktree: Option<&TaskId>,
        request: ext_git_contract::GitActionRequest,
    ) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        let action = request.action.clone();
        let result = self.backend.execute(&workspace, worktree, request);
        if action.is_mutation() {
            self.worktree_refreshed = None;
        }
        if let Ok(result) = &result {
            self.clear_inspection();
            if matches!(action, ext_git_contract::GitAction::Stashes) {
                self.stash_refs = result
                    .stashes
                    .iter()
                    .map(|stash| (stash.index, stash.oid.clone()))
                    .collect();
            }
            if let ext_git_contract::GitAction::Diff { path, staged } = action {
                self.inspection = Some(GitDiffSelection {
                    worktree: worktree.cloned(),
                    repository_id: None,
                    path: path.clone(),
                    staged,
                });
                self.selected_diff = result.diff.clone();
            } else {
                self.action_output = result.output.clone();
            }
        }
        // Merge/Pull等の失敗でも競合中のStatusへ更新する。
        let refreshed = self.refresh(&workspace);
        result?;
        refreshed?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::updates::apply_git_status;
    use sf_protocol::editor_core::WorkspaceId;

    #[test]
    fn stale_git_events_do_not_replace_newer_revision() {
        let snapshot = |revision| ext_git_contract::GitSnapshot {
            workspace_id: WorkspaceId::new("workspace"),
            worktree_id: None,
            revision,
            branch: format!("branch-{revision}"),
            head: String::new(),
            files: vec![],
        };
        let mut current = None;
        assert!(apply_git_status(&mut current, snapshot(15)));
        assert!(!apply_git_status(&mut current, snapshot(14)));
        assert_eq!(current.unwrap().branch, "branch-15");
    }
}
