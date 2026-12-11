use ext_git_contract::GitError;
use sf_protocol::editor_core::WorkspaceId;

use super::GitSession;

impl GitSession {
    pub fn rescan_repositories(&mut self) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        self.repositories = self.backend.repositories(&workspace)?;
        self.refresh(&workspace)?;
        Ok(())
    }

    pub fn refresh_worktrees(&mut self) -> Result<(), GitError> {
        let workspace = self.workspace()?.clone();
        let worktrees = self.backend.worktrees(&workspace)?;
        let mut statuses = Vec::new();
        for tree in worktrees
            .iter()
            .filter(|tree| tree.state != ext_git_contract::WorktreeState::Discarded)
        {
            if let Some((_, status)) = self
                .worktree_statuses
                .iter()
                .find(|(id, _)| id == &tree.worktree_id)
            {
                statuses.push((tree.worktree_id.clone(), status.clone()));
            } else if let Ok(status) = self.backend.status(&workspace, Some(&tree.worktree_id)) {
                statuses.push((tree.worktree_id.clone(), status));
            }
        }
        self.worktrees = worktrees;
        self.worktree_statuses = statuses;
        Ok(())
    }

    pub fn refresh(&mut self, workspace: &WorkspaceId) -> Result<bool, GitError> {
        let workspace_changed = self.workspace_id.as_ref() != Some(workspace);
        let repositories = if workspace_changed {
            self.backend.repositories(workspace)?
        } else {
            self.repositories.clone()
        };
        let mut repository_statuses = Vec::with_capacity(repositories.len());
        let mut repository_errors = Vec::new();
        for repository in &repositories {
            match self.backend.repository_status(workspace, &repository.id) {
                Ok(status) => repository_statuses.push((repository.clone(), status)),
                Err(error) => {
                    if !workspace_changed
                        && let Some((_, previous)) = self
                            .repository_statuses
                            .iter()
                            .find(|(current, _)| current.id == repository.id)
                    {
                        repository_statuses.push((repository.clone(), previous.clone()));
                    }
                    repository_errors.push((repository.clone(), error));
                }
            }
        }
        let status = repository_statuses
            .iter()
            .find(|(repository, _)| repository.id == "root")
            .map(|(_, status)| status.clone());
        let refresh_worktrees = status.is_some()
            && (workspace_changed
                || self
                    .worktree_refreshed
                    .is_none_or(|time| time.elapsed() >= std::time::Duration::from_secs(15)));
        let (worktrees, worktree_statuses) = if refresh_worktrees {
            let worktrees = self.backend.worktrees(workspace)?;
            let statuses = worktrees
                .iter()
                .filter(|worktree| worktree.state != ext_git_contract::WorktreeState::Discarded)
                .filter_map(|worktree| {
                    self.backend
                        .status(workspace, Some(&worktree.worktree_id))
                        .ok()
                        .map(|status| (worktree.worktree_id.clone(), status))
                })
                .collect::<Vec<_>>();
            (worktrees, statuses)
        } else if status.is_none() {
            (Vec::new(), Vec::new())
        } else {
            (self.worktrees.clone(), self.worktree_statuses.clone())
        };
        let changed = workspace_changed
            || self.status != status
            || self.repository_statuses != repository_statuses
            || self.repository_errors != repository_errors
            || self.worktrees != worktrees
            || self.worktree_statuses != worktree_statuses;
        if workspace_changed {
            self.clear_inspection();
        }
        self.workspace_id = Some(workspace.clone());
        if refresh_worktrees {
            self.worktree_refreshed = Some(web_time::Instant::now());
        }
        if status.is_none() {
            self.worktree_refreshed = None;
        }
        self.status = status;
        self.repositories = repositories;
        self.repository_statuses = repository_statuses;
        self.repository_errors = repository_errors;
        self.last_refresh_error = None;
        self.worktrees = worktrees;
        self.worktree_statuses = worktree_statuses;
        Ok(changed)
    }

    pub fn reconcile_git_update(&mut self, update: ext_git_contract::GitUpdate) -> bool {
        let is_snapshot = matches!(&update, ext_git_contract::GitUpdate::Snapshot(_));
        let mut reconciliation_error = None;
        if is_snapshot {
            if let Err(error) = self.rescan_repositories() {
                reconciliation_error = Some(error);
            }
            if self.status().is_some()
                && let Err(error) = self.refresh_worktrees()
                && reconciliation_error.is_none()
            {
                reconciliation_error = Some(error);
            }
        }
        let changed = self.apply_git_update(update);
        if is_snapshot {
            self.last_refresh_error = reconciliation_error;
        }
        changed
    }

    pub(super) fn workspace(&self) -> Result<&WorkspaceId, GitError> {
        self.workspace_id.as_ref().ok_or_else(|| {
            GitError::new(
                ext_git_contract::GitErrorKind::NotRepository,
                "Workspace がありません",
            )
        })
    }
}
