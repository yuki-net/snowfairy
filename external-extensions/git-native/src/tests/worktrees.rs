use super::{host_api, take};
use crate::{ByteView, OwnedBytes, STATUS_OK, snowfairy_extension_v1};
use serde_json::{Value, json};

#[test]
fn worktree_operations_return_client_snapshots() {
    // Client は WorktreeSnapshot（workspace_id + worktree_id）として読む。TaskWorktree の
    // まま返すと全 worktree 操作が「応答が不正」になるため、ABI 越しの形を固定する。
    let directory = tempfile::tempdir().unwrap();
    let repo = directory.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "snowfairy@example.invalid"]);
    git(&["config", "user.name", "Snowfairy Test"]);
    std::fs::write(repo.join("note.txt"), "base\n").unwrap();
    git(&["add", "note.txt"]);
    git(&["commit", "-q", "-m", "initial"]);

    let mut calls = Vec::new();
    let host = host_api(&mut calls);
    let api = unsafe { &*snowfairy_extension_v1() };
    let mut instance = std::ptr::null_mut();
    let mut out = OwnedBytes::EMPTY;
    assert_eq!(
        unsafe { api.activate.unwrap()(&host, &mut instance, &mut out) },
        STATUS_OK
    );
    let mut dispatch = |operation: &str, payload: Value| {
        let result = unsafe {
            api.dispatch.unwrap()(
                instance,
                ByteView::from_bytes(operation.as_bytes()),
                ByteView::from_bytes(payload.to_string().as_bytes()),
                ByteView::from_bytes(b"session"),
                ByteView::from_bytes(b"workspace-1"),
                &mut out,
            )
        };
        (result, unsafe { take(out) })
    };

    let root = repo.canonicalize().unwrap();
    let root_text = root.to_string_lossy().replace('\\', "/");
    let base = json!({ "workspace_id": "workspace-1", "root": root_text });

    let (status, body) = dispatch("git.v1.create_worktree", base.clone());
    assert_eq!(status, STATUS_OK, "{body}");
    let result: Value = serde_json::from_str(&body).unwrap();
    let created: ext_git_contract::WorktreeSnapshot =
        serde_json::from_value(result["worktree"].clone())
            .expect("create_worktree は WorktreeSnapshot を返す");
    assert_eq!(created.workspace_id.as_str(), "workspace-1");

    let (status, body) = dispatch("git.v1.worktrees", base.clone());
    assert_eq!(status, STATUS_OK, "{body}");
    let result: Value = serde_json::from_str(&body).unwrap();
    let listed: Vec<ext_git_contract::WorktreeSnapshot> =
        serde_json::from_value(result["worktrees"].clone())
            .expect("worktrees は WorktreeSnapshot の配列を返す");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].worktree_id, created.worktree_id);

    let (status, body) = dispatch(
        "git.v1.import_file",
        json!({
            "workspace_id": "workspace-1",
            "root": root_text,
            "worktree_id": created.worktree_id.as_str(),
            "path": "note.txt",
        }),
    );
    assert_eq!(status, STATUS_OK, "{body}");
    let result: Value = serde_json::from_str(&body).unwrap();
    let imported: ext_git_contract::WorktreeSnapshot =
        serde_json::from_value(result["worktree"].clone())
            .expect("import_file は WorktreeSnapshot を返す");
    assert_eq!(imported.state, ext_git_contract::WorktreeState::Integrated);

    let (status, body) = dispatch(
        "git.v1.discard_worktree",
        json!({
            "workspace_id": "workspace-1",
            "root": root_text,
            "worktree_id": created.worktree_id.as_str(),
        }),
    );
    assert_eq!(status, STATUS_OK, "{body}");
    let result: Value = serde_json::from_str(&body).unwrap();
    let discarded: ext_git_contract::WorktreeSnapshot =
        serde_json::from_value(result["worktree"].clone())
            .expect("discard_worktree は WorktreeSnapshot を返す");
    assert_eq!(discarded.state, ext_git_contract::WorktreeState::Discarded);

    assert_eq!(
        unsafe { api.deactivate.unwrap()(instance, &mut out) },
        STATUS_OK
    );
}

#[test]
fn absolute_file_paths_in_status_are_rejected() {
    let status = ext_git_contract::RepositoryStatus {
        root: std::path::PathBuf::from("/repo"),
        branch: "main".into(),
        head: "abc".into(),
        files: vec![ext_git_contract::ChangedFile {
            path: std::path::PathBuf::from("/outside/secret.txt"),
            old_path: None,
            kind: ext_git_contract::ChangeKind::Modified,
            staged: false,
        }],
    };
    assert!(
        crate::state::project_status(&status, "workspace-1", None).is_err(),
        "absolute file path must not reach the wire"
    );
}
