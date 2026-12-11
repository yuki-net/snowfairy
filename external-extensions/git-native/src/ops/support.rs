use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use ext_git_contract::{GitActionRequest, GitBackend, TaskWorktree, WorktreeSnapshot};
use serde::Deserialize;
use serde_json::Value;

use crate::paths::{relative, require_within};
use crate::state::{ExtensionState, error_json, git_error};

static NEXT_WORKTREE: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize)]
pub(super) struct Common {
    pub(super) workspace_id: String,
    pub(super) root: String,
}

#[derive(Deserialize)]
pub(super) struct StatusRequest {
    #[serde(flatten)]
    pub(super) common: Common,
    pub(super) repository_id: Option<String>,
    pub(super) worktree_id: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct DiffRequest {
    #[serde(flatten)]
    pub(super) common: Common,
    pub(super) repository_id: Option<String>,
    pub(super) worktree_id: Option<String>,
    pub(super) path: String,
}

#[derive(Deserialize)]
pub(super) struct ActionRequest {
    #[serde(flatten)]
    pub(super) common: Common,
    pub(super) repository_id: Option<String>,
    pub(super) worktree_id: Option<String>,
    pub(super) request: GitActionRequest,
}

#[derive(Deserialize)]
pub(super) struct WorktreeRequest {
    #[serde(flatten)]
    pub(super) common: Common,
    pub(super) worktree_id: String,
}

/// Host の path 解決契約の要求。
#[derive(Deserialize)]
pub(super) struct ResolveWorktreeRequest {
    #[serde(flatten)]
    pub(super) common: Common,
    pub(super) resource_id: String,
}

#[derive(Deserialize)]
pub(super) struct WorktreeMutationRequest {
    #[serde(flatten)]
    pub(super) common: Common,
    pub(super) worktree_id: String,
    pub(super) path: Option<String>,
}

pub(super) fn common(payload: &Value) -> Result<Common, String> {
    serde_json::from_value(payload.clone()).map_err(|_| "invalid payload".to_owned())
}

pub(super) fn root_of(common: &Common) -> Result<PathBuf, String> {
    let path = PathBuf::from(&common.root);
    if !path.is_absolute() {
        return Err("root must be absolute".to_owned());
    }
    Ok(path)
}

fn require_safe_id(text: &str) -> Result<(), String> {
    if text.is_empty()
        || text.len() > 128
        || !text
            .bytes()
            .all(|value| value.is_ascii_alphanumeric() || value == b'-' || value == b'_')
    {
        return Err("invalid worktree id".to_owned());
    }
    Ok(())
}

pub(super) fn worktree_snapshot(tree: &TaskWorktree, workspace_id: &str) -> WorktreeSnapshot {
    WorktreeSnapshot {
        workspace_id: sf_protocol::editor_core::WorkspaceId::new(workspace_id),
        worktree_id: tree.task_id.clone(),
        base_commit: tree.base_commit.clone(),
        state: tree.state,
        conflict: tree.conflict.clone(),
    }
}

pub(super) fn repository_root(directory: &Path) -> Value {
    directory
        .canonicalize()
        .unwrap_or_else(|_| directory.to_owned())
        .to_string_lossy()
        .into_owned()
        .into()
}

pub(super) fn worktree(
    state: &ExtensionState,
    root: &Path,
    worktree_id: &str,
) -> Result<TaskWorktree, String> {
    require_safe_id(worktree_id)?;
    let task = sf_protocol::editor_core::TaskId::new(worktree_id);
    state
        .backend()
        .worktrees(root)
        .map_err(git_error)?
        .into_iter()
        .find(|tree| tree.task_id == task && same_root(&tree.repository_root, root))
        .ok_or_else(|| error_json("invalid_output", "worktree not found"))
}

pub(super) fn directory(
    state: &ExtensionState,
    root: &Path,
    repository_id: Option<&str>,
    worktree_id: Option<&str>,
) -> Result<PathBuf, String> {
    if let Some(worktree_id) = worktree_id {
        return Ok(worktree(state, root, worktree_id)?.path);
    }
    match repository_id {
        None | Some("root") => Ok(root.to_owned()),
        Some(id) => {
            let relative = relative(
                id.strip_prefix("path:")
                    .ok_or_else(|| "invalid repository id".to_owned())?,
            )?;
            let directory = root.join(relative);
            require_within(root, &directory)?;
            Ok(directory)
        }
    }
}

pub(super) fn allocate_worktree_id(trees: &[TaskWorktree]) -> sf_protocol::editor_core::TaskId {
    loop {
        let sequence = NEXT_WORKTREE.fetch_add(1, Ordering::Relaxed);
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let id = sf_protocol::editor_core::TaskId::new(format!(
            "task-{millis}-{}-{sequence}",
            std::process::id()
        ));
        if !trees.iter().any(|tree| tree.task_id == id) {
            return id;
        }
    }
}

pub(super) fn same_root(left: &Path, right: &Path) -> bool {
    left == right
        || left
            .canonicalize()
            .is_ok_and(|left| right.canonicalize().is_ok_and(|right| left == right))
}
