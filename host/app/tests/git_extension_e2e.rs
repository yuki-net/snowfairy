//! git 拡張の end-to-end 検証 (#491)。
//!
//! 実際にビルドした native git 拡張（`git-extension-native` の cdylib）を署名済み package として
//! 導入した Host を起動し、実 git repository を開いて、汎用の `host.extensions.dispatch` と
//! `extension.event` だけで status が観測できることを確認する。本体の wire 契約には
//! Git 固有の操作・イベントは存在しない。
//!
//! git_extensions route（Windows）でだけ実行する。fixture が無い環境（host / desktop route）では
//! 実 git を実行せずに pass する。fixture は環境変数で渡す（リポジトリルートからの相対 path）:
//! - `LAPIS_GIT_EXTENSION_DLL`: `cargo build -p ext-git-native` の成果物
//! - `LAPIS_DEV_EXTENSION_HOST`: `cargo build -p host-extension-runtime --bin lapis-extension-host` の成果物
//!
//! git_extensions route は `LAPIS_REQUIRE_GIT_FIXTURE=1` を渡す。この環境変数があるときに
//! fixture が無ければ失敗するため、route の緑は e2e を実行したことを意味する。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sf_protocol::wire::{EventBody, HostExtensionDispatchRequest};

#[path = "git_extension_e2e/support.rs"]
mod support;

use support::*;

#[test]
fn host_runs_git_extension_and_delivers_generic_events() {
    let Some((dll, _worker)) = fixture() else {
        eprintln!(
            "skip: LAPIS_GIT_EXTENSION_DLL / LAPIS_DEV_EXTENSION_HOST が無いため実 git を実行しない"
        );
        return;
    };
    let image = std::fs::read(&dll).unwrap();
    assert!(
        image.len() <= 8 * 1024 * 1024,
        "native image が上限を超える"
    );

    // 実 git repository。
    let repo_dir = tempfile::tempdir().unwrap();
    let repo = repo_dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(
        &repo,
        &["config", "user.email", "snowfairy@example.invalid"],
    );
    git(&repo, &["config", "user.name", "Snowfairy Test"]);
    std::fs::write(repo.join("note.txt"), "base\n").unwrap();
    git(&repo, &["add", "note.txt"]);
    git(&repo, &["commit", "-q", "-m", "initial"]);
    let repo = repo.canonicalize().unwrap();

    // 再起動で git 拡張が native 拡張として起動する。
    let (_state, host) = installed_git_host(&dll);

    let client = host.connect(&repo).unwrap();
    let workspace = client.workspace_id().clone();
    let events = client.subscribe().unwrap();
    let backend: host_app::BackendClient = host.clone().into();
    let dispatch = |operation: &str, payload: Value| {
        backend.dispatch_extension(
            workspace.clone(),
            HostExtensionDispatchRequest {
                id: "snowfairy.git".to_owned(),
                operation: operation.to_owned(),
                payload: payload.to_string(),
            },
        )
    };
    let call = |operation: &str, payload: Value| -> Result<Value, String> {
        dispatch(operation, payload)
            .map_err(|error| error.to_string())
            .and_then(|response| {
                serde_json::from_str(&response.result).map_err(|error| error.to_string())
            })
    };

    // 能力の既定は未承認。読み取りもまだ承認していないので git 操作は拒否される。
    assert!(
        dispatch("git.v1.repositories", json!({})).is_err(),
        "未承認の間は git 操作を拒否する"
    );

    // workspace.git.read を承認すると読み取り操作が動く。
    approve(&host, "workspace.git.read");
    let repositories = call("git.v1.repositories", json!({})).unwrap();
    let repositories = repositories["repositories"].as_array().unwrap();
    assert_eq!(repositories.len(), 1);
    assert_eq!(repositories[0]["id"], "root");

    // status 操作の結果と、拡張が発行した extension.event を観測する。
    let status = call("git.v1.status", json!({ "repository_id": "root" })).unwrap();
    let status = &status["snapshot"];
    assert_eq!(status["branch"], "main");
    assert_eq!(status["files"].as_array().unwrap().len(), 0);
    let head = status["head"].as_str().unwrap().to_owned();

    // Client が payload に root / workspace_id を偽装しても、Host は Session の
    // Workspace の値で上書きする。
    let other = repo_dir.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "-q", "-b", "other"]);
    git(
        &other,
        &["config", "user.email", "snowfairy@example.invalid"],
    );
    git(&other, &["config", "user.name", "Snowfairy Test"]);
    std::fs::write(other.join("secret.txt"), "secret\n").unwrap();
    git(&other, &["add", "secret.txt"]);
    git(&other, &["commit", "-q", "-m", "other"]);
    let spoof = call(
        "git.v1.status",
        json!({
            "repository_id": "root",
            "root": other.canonicalize().unwrap().to_string_lossy(),
            "workspace_id": "forged",
        }),
    )
    .unwrap();
    assert_eq!(spoof["snapshot"]["branch"], "main");
    assert_eq!(spoof["snapshot"]["workspace_id"], workspace.as_str());

    let mut saw_status_event = false;
    let deadline = Instant::now() + Duration::from_secs(15);
    while !saw_status_event {
        let event = events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("git.status_changed event を待つ");
        if let EventBody::ExtensionEvent {
            extension_id,
            topic,
            payload,
            ..
        } = event.body
            && extension_id == "snowfairy.git"
            && topic == "git.status_changed"
        {
            let repository = payload.as_value();
            assert_eq!(repository["repository_id"], "root");
            assert_eq!(repository["status"]["branch"], "main");
            saw_status_event = true;
        }
    }

    // 書き込み操作は workspace.git.write の承認が必要（承認済みコマンド実行）。
    let stage = || {
        call(
            "git.v1.action",
            json!({
                "repository_id": "root",
                "request": {
                    "action": { "action": "stage", "path": "note.txt" },
                    "expected_head": head,
                },
            }),
        )
    };
    assert!(stage().is_err(), "write 未承認の間は書き込み操作を拒否する");
    approve(&host, "workspace.git.write");
    assert!(stage().is_ok(), "承認後は stage が動く");

    // Worktree の作成と作業ディレクトリの解決は、実拡張が持つ worktree の状態に依存する。
    // 実拡張はユーザーの領域へ Worktree を作るため、解決先は Git 自身の列挙と突き合わせ、
    // テストの終わりに破棄して残さない。
    let before = worktree_paths(&repo);
    let created = call("git.v1.create_worktree", json!({})).unwrap();
    let created_id = created["worktree"]["worktree_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let added: Vec<PathBuf> = worktree_paths(&repo)
        .into_iter()
        .filter(|path| !before.contains(path))
        .collect();
    assert_eq!(added.len(), 1, "作成された Worktree: {added:?}");
    let resolved = call(
        "git.v1.worktree",
        json!({ "worktree_id": created_id.clone() }),
    )
    .unwrap();
    let resolved = PathBuf::from(resolved["worktree"]["path"].as_str().unwrap());
    assert_eq!(
        resolved.canonicalize().unwrap(),
        added[0],
        "git.v1.worktree は作成された Worktree の作業ディレクトリを返す"
    );
    call(
        "git.v1.discard_worktree",
        json!({ "worktree_id": created_id }),
    )
    .unwrap();
    assert!(!resolved.exists(), "破棄した Worktree の path は消える");

    // working tree を変更すると、拡張の監視経由で再計算された status が event で届く。
    std::fs::write(repo.join("note.txt"), "base\nchanged\n").unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let event = events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("変更後の git.status_changed event を待つ");
        if let EventBody::ExtensionEvent {
            extension_id,
            topic,
            payload,
            ..
        } = event.body
            && extension_id == "snowfairy.git"
            && topic == "git.status_changed"
            && payload.as_value()["status"]["files"]
                .as_array()
                .is_some_and(|files| files.iter().any(|file| file["path"] == "note.txt"))
        {
            assert!(
                payload.as_value()["status"]["revision"]
                    .as_u64()
                    .unwrap_or(0)
                    > status["revision"].as_u64().unwrap_or(0)
            );
            break;
        }
    }
    let _ = workspace;
}

#[test]
fn discard_worktree_needs_only_write_capability() {
    let Some((dll, _worker)) = fixture() else {
        eprintln!(
            "skip: LAPIS_GIT_EXTENSION_DLL / LAPIS_DEV_EXTENSION_HOST が無いため実 git を実行しない"
        );
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let repo = directory.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(
        &repo,
        &["config", "user.email", "snowfairy@example.invalid"],
    );
    git(&repo, &["config", "user.name", "Snowfairy Test"]);
    std::fs::write(repo.join("note.txt"), "base\n").unwrap();
    git(&repo, &["add", "note.txt"]);
    git(&repo, &["commit", "-q", "-m", "initial"]);
    let repo = repo.canonicalize().unwrap();

    let (_state, host) = installed_git_host(&dll);
    // write だけを承認する。破棄前の path 解決は Host 内部で行うため read は不要。
    approve(&host, "workspace.git.write");
    let client = host.connect(&repo).unwrap();
    let workspace = client.workspace_id().clone();
    let backend: host_app::BackendClient = host.clone().into();
    let dispatch = |operation: &str, payload: Value| {
        backend.dispatch_extension(
            workspace.clone(),
            HostExtensionDispatchRequest {
                id: "snowfairy.git".to_owned(),
                operation: operation.to_owned(),
                payload: payload.to_string(),
            },
        )
    };
    let created = dispatch("git.v1.create_worktree", json!({})).unwrap();
    let created: Value = serde_json::from_str(&created.result).unwrap();
    let worktree_id = created["worktree"]["worktree_id"]
        .as_str()
        .unwrap()
        .to_owned();

    assert!(
        dispatch(
            "git.v1.discard_worktree",
            json!({ "worktree_id": worktree_id })
        )
        .is_ok(),
        "workspace.git.write だけで worktree を破棄できる"
    );
}
