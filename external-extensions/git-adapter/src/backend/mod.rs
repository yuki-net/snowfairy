use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use ext_git_contract::{
    FileDiff, GitBackend, GitError, GitErrorKind, RepositoryStatus, TaskWorktree,
};

use crate::support::git_repository_gate;
use crate::{atomic, git_watch};

mod repositories;
mod status;
mod worktrees;

#[derive(Clone)]
pub struct LocalGitBackend {
    state_root: PathBuf,
    worktree_root: PathBuf,
}

impl LocalGitBackend {
    pub fn new(state_root: PathBuf, worktree_root: PathBuf) -> Self {
        Self {
            state_root,
            worktree_root,
        }
    }

    pub fn user_default() -> Self {
        let base = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join(sf_protocol::app_identity::HOST.data_directory_name());
        Self::new(base.join("git-v1"), base.join("worktrees"))
    }

    fn record_path(&self, task_id: &sf_protocol::editor_core::TaskId) -> PathBuf {
        self.state_root
            .join(format!("worktree-{}.json", task_id.as_str()))
    }

    fn save_worktree(&self, worktree: &TaskWorktree) -> Result<(), GitError> {
        atomic::atomic_json_write(&self.record_path(&worktree.task_id), worktree)
            .map_err(|error| GitError::new(GitErrorKind::Io, error.to_string()))
    }
}

impl GitBackend for LocalGitBackend {
    fn watch_repository(
        &self,
        repository: &Path,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Box<dyn ext_git_contract::GitWatch>, GitError> {
        Ok(Box::new(git_watch::LocalGitWatch::new(repository, notify)?))
    }

    fn discover_repositories(&self, workspace: &Path) -> Result<Vec<PathBuf>, GitError> {
        repositories::discover_repositories(workspace)
    }

    fn execute(
        &self,
        repository: &Path,
        request: ext_git_contract::GitActionRequest,
    ) -> Result<ext_git_contract::GitActionResult, GitError> {
        let gate = git_repository_gate(repository)?;
        let _guard = gate
            .lock()
            .map_err(|_| GitError::new(GitErrorKind::Io, "Repositoryの操作lockが利用できません"))?;
        self.execute_action(repository, request)
    }

    fn status(&self, repository: &Path) -> Result<RepositoryStatus, GitError> {
        status::status(repository)
    }

    fn diff(&self, repository: &Path, path: &Path) -> Result<FileDiff, GitError> {
        status::diff(repository, path)
    }

    fn create_worktree(
        &self,
        repository: &Path,
        task_id: &sf_protocol::editor_core::TaskId,
    ) -> Result<TaskWorktree, GitError> {
        worktrees::create_worktree(self, repository, task_id)
    }

    fn worktrees(&self, repository: &Path) -> Result<Vec<TaskWorktree>, GitError> {
        worktrees::worktrees(self, repository)
    }

    fn import_file(&self, worktree: &TaskWorktree, path: &Path) -> Result<TaskWorktree, GitError> {
        worktrees::import_file(self, worktree, path)
    }

    fn discard_worktree(&self, worktree: &TaskWorktree) -> Result<TaskWorktree, GitError> {
        worktrees::discard_worktree(self, worktree)
    }
}
