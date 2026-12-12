//! `git.v1.*` dispatch 操作と Host 専用通知の実装。
//!
//! payload の `root` と `workspace_id` は Host が dispatch 時に付与する。Client は
//! 相対 path と worktree ID だけを送り、絶対 path は拡張の中だけで扱う。

use ext_git_contract::GitBackend;
use serde_json::{Value, json};

use crate::paths::require_path_within;
use crate::state::{ExtensionState, git_error, project_status, relative_path, repository_snapshot};

use support::{
    ActionRequest, DiffRequest, ResolveWorktreeRequest, StatusRequest, WorktreeMutationRequest,
    WorktreeRequest, allocate_worktree_id, common, directory, repository_root, root_of, same_root,
    worktree, worktree_snapshot,
};

mod support;

/// dispatch の操作名。
pub(crate) const OP_REPOSITORIES: &str = "git.v1.repositories";
pub(crate) const OP_STATUS: &str = "git.v1.status";
pub(crate) const OP_DIFF: &str = "git.v1.diff";
pub(crate) const OP_ACTION: &str = "git.v1.action";
pub(crate) const OP_WORKTREES: &str = "git.v1.worktrees";
pub(crate) const OP_WORKTREE: &str = "git.v1.worktree";
pub(crate) const OP_CREATE_WORKTREE: &str = "git.v1.create_worktree";
pub(crate) const OP_IMPORT_FILE: &str = "git.v1.import_file";
pub(crate) const OP_DISCARD_WORKTREE: &str = "git.v1.discard_worktree";

/// Host 専用の監視通知（extension-runtime の WORKSPACE_EVENT_OPERATION）。
pub(crate) const WORKSPACE_EVENT_OPERATION: &str = "snowfairy.system.workspace_event";
/// Host 専用のライフサイクル通知。現状は受け取るだけで何もしない。
pub(crate) const SESSION_DETACHED_OPERATION: &str = "snowfairy.system.session-detached";
pub(crate) const RELEASE_CLAIMS_OPERATION: &str = "snowfairy.system.release-claims";

/// git.v1.* と Host 専用通知を処理する。
pub(crate) fn handle(
    state: &mut ExtensionState,
    operation: &str,
    payload: &Value,
) -> Result<Value, String> {
    match operation {
        OP_REPOSITORIES => {
            let request = common(payload)?;
            let root = root_of(&request)?;
            state.watch_workspace(&request.workspace_id, &root);
            let backend = state.backend();
            let found = backend.discover_repositories(&root).map_err(git_error)?;
            let repositories = found
                .iter()
                .map(|path| repository_snapshot(&root, path))
                .collect::<Result<Vec<_>, _>>()?;
            state.publish_repositories(&request.workspace_id, repositories.clone());
            Ok(json!({
                "repositories": repositories,
                "repository_root": request.root,
            }))
        }
        OP_STATUS => {
            let request: StatusRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            state.watch_workspace(&request.common.workspace_id, &root);
            let directory = directory(
                state,
                &root,
                request.repository_id.as_deref(),
                request.worktree_id.as_deref(),
            )?;
            let status = state.backend().status(&directory).map_err(git_error)?;
            let worktree = request
                .worktree_id
                .as_deref()
                .map(sf_protocol::editor_core::TaskId::new);
            let mut snapshot =
                project_status(&status, &request.common.workspace_id, worktree.clone())?;
            // worktree の status は repository 一覧の id にはならないため event としては出さず、
            // 応答だけに載せる（worktree の変化は worktrees_changed で届く）。
            if worktree.is_none()
                && let Ok(id) = ExtensionState::repository_id(&root, &directory)
            {
                snapshot.revision =
                    state.publish_status(&request.common.workspace_id, id, snapshot.clone());
            }
            Ok(json!({
                "snapshot": snapshot,
                "repository_root": repository_root(&directory),
            }))
        }
        OP_DIFF => {
            let request: DiffRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            state.watch_workspace(&request.common.workspace_id, &root);
            let directory = directory(
                state,
                &root,
                request.repository_id.as_deref(),
                request.worktree_id.as_deref(),
            )?;
            let diff = state
                .backend()
                .diff(&directory, &require_path_within(&directory, &request.path)?)
                .map_err(git_error)?;
            Ok(json!({
                "diff": {
                    "path": relative_path(&diff.path),
                    "additions": diff.additions,
                    "deletions": diff.deletions,
                    "patch": diff.patch,
                    "binary": diff.binary,
                },
                "repository_root": repository_root(&directory),
            }))
        }
        OP_ACTION => {
            let request: ActionRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            state.watch_workspace(&request.common.workspace_id, &root);
            let directory = directory(
                state,
                &root,
                request.repository_id.as_deref(),
                request.worktree_id.as_deref(),
            )?;
            let mutation = request.request.action.is_mutation();
            if let Some(path) = request.request.action.path() {
                require_path_within(&directory, path)?;
            }
            let result = state
                .backend()
                .execute(&directory, request.request)
                .map_err(git_error)?;
            if mutation
                && let Ok(status) = state.backend().status(&directory)
                && let Ok(id) = ExtensionState::repository_id(&root, &directory)
            {
                let snapshot = project_status(&status, &request.common.workspace_id, None)?;
                state.publish_status(&request.common.workspace_id, id, snapshot);
            }
            Ok(json!({
                "result": result,
                "repository_root": repository_root(&directory),
            }))
        }
        OP_WORKTREES => {
            let request = common(payload)?;
            let root = root_of(&request)?;
            state.watch_workspace(&request.workspace_id, &root);
            let trees = state
                .backend()
                .worktrees(&root)
                .map_err(git_error)?
                .into_iter()
                .filter(|tree| same_root(&tree.repository_root, &root))
                .map(|tree| worktree_snapshot(&tree, &request.workspace_id))
                .collect::<Vec<_>>();
            Ok(json!({
                "worktrees": trees,
                "repository_root": request.root,
            }))
        }
        OP_WORKTREE => {
            let request: WorktreeRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            let tree = worktree(state, &root, &request.worktree_id)?;
            Ok(json!({
                "worktree": tree,
                "repository_root": request.common.root,
            }))
        }
        OP_CREATE_WORKTREE => {
            let request = common(payload)?;
            let root = root_of(&request)?;
            state.watch_workspace(&request.workspace_id, &root);
            let trees = state
                .backend()
                .worktrees(&root)
                .map_err(git_error)?
                .into_iter()
                .filter(|tree| same_root(&tree.repository_root, &root))
                .collect::<Vec<_>>();
            let task = allocate_worktree_id(&trees);
            let tree = state
                .backend()
                .create_worktree(&root, &task)
                .map_err(git_error)?;
            let snapshot = worktree_snapshot(&tree, &request.workspace_id);
            state.publish_worktree(&request.workspace_id, snapshot.clone());
            Ok(json!({
                "worktree": snapshot,
                "repository_root": request.root,
            }))
        }
        OP_IMPORT_FILE => {
            let request: WorktreeMutationRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            state.watch_workspace(&request.common.workspace_id, &root);
            let path = request
                .path
                .as_deref()
                .ok_or_else(|| "invalid payload".to_owned())?;
            let tree = worktree(state, &root, &request.worktree_id)?;
            // source（worktree）と destination（repository_root）の両方を、symlink を
            // 解決した ancestor まで含めて検証する。
            require_path_within(&tree.path, path)?;
            let path = require_path_within(&tree.repository_root, path)?;
            let tree = state
                .backend()
                .import_file(&tree, &path)
                .map_err(git_error)?;
            let snapshot = worktree_snapshot(&tree, &request.common.workspace_id);
            state.publish_worktree(&request.common.workspace_id, snapshot.clone());
            Ok(json!({
                "worktree": snapshot,
                "repository_root": request.common.root,
            }))
        }
        OP_DISCARD_WORKTREE => {
            let request: WorktreeMutationRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            state.watch_workspace(&request.common.workspace_id, &root);
            let tree = worktree(state, &root, &request.worktree_id)?;
            let tree = state.backend().discard_worktree(&tree).map_err(git_error)?;
            let snapshot = worktree_snapshot(&tree, &request.common.workspace_id);
            state.publish_worktree(&request.common.workspace_id, snapshot.clone());
            Ok(json!({
                "worktree": snapshot,
                "repository_root": request.common.root,
            }))
        }
        // Host の path 解決契約。Host は worktree の DTO を知らず、必要な項目だけを受ける。
        operation if operation == sf_protocol::extension_paths::RESOLVE_OPERATION => {
            let request: ResolveWorktreeRequest =
                serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")?;
            let root = root_of(&request.common)?;
            let tree = worktree(state, &root, &request.resource_id)?;
            let response = sf_protocol::extension_paths::ResolveResponse {
                repository_root: repository_root(&root)
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                path: tree.path.to_string_lossy().into_owned(),
                discarded: tree.state == ext_git_contract::WorktreeState::Discarded,
            };
            serde_json::to_value(response).map_err(|error| error.to_string())
        }
        WORKSPACE_EVENT_OPERATION => {
            let workspace_id = payload
                .get("workspace_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "invalid payload".to_owned())?;
            state.refresh_workspace(workspace_id)
        }
        SESSION_DETACHED_OPERATION | RELEASE_CLAIMS_OPERATION => Ok(json!({})),
        _ => Err(format!("unknown operation: {operation}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::relative;

    #[test]
    fn relative_paths_only_reject_escaping_forms() {
        // POSIX の正当なファイル名（`:` を含む）は許可する。
        assert!(relative("notes:draft.txt").is_ok());
        assert!(relative("sub/notes:draft.txt").is_ok());
        // drive prefix と `..` は拒否する。
        assert!(relative("C:/outside").is_err());
        assert!(relative("../outside").is_err());
        assert!(relative("sub/../outside").is_err());
        assert!(relative("sub\\child").is_err());
    }

    #[test]
    fn action_paths_stay_inside_the_working_directory() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("note.txt"), "base").unwrap();
        std::fs::write(root.join("sub/child.txt"), "base").unwrap();

        assert!(require_path_within(&root, "note.txt").is_ok());
        assert!(require_path_within(&root, "sub/child.txt").is_ok());
        // 削除済みファイルも、親が Workspace 内なら stage / unstage できる。
        assert!(require_path_within(&root, "deleted.txt").is_ok());
        for path in [
            "../outside.txt",
            "/absolute.txt",
            "C:/outside.txt",
            "sub/../../x",
        ] {
            assert!(
                require_path_within(&root, path).is_err(),
                "{path} must be rejected"
            );
        }
    }
}
