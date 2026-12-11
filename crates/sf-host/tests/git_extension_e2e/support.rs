//! git 拡張 e2e の fixture。署名済み package の組み立てと、実 git の実行をまとめる。

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer as _, SigningKey};
use sf_host::BackendHost;
use sha2::Digest as _;

/// テスト用の署名鍵。リポジトリの鍵ではない。
const TEST_KEY_ID: &str = "snowfairy-git-e2e-test";

/// 実行環境に fixture があるか。無ければ実 git を実行せず pass する。
///
/// git_extensions route は `LAPIS_REQUIRE_GIT_FIXTURE=1` を渡す。その環境で fixture が
/// 無い場合は失敗させ、route が緑でも実際には何も実行していない状態を防ぐ。
pub(super) fn fixture() -> Option<(PathBuf, PathBuf)> {
    let resolved = resolve_fixture();
    if resolved.is_none() {
        assert!(
            std::env::var_os("LAPIS_REQUIRE_GIT_FIXTURE").is_none(),
            "git 拡張の e2e fixture がありません: LAPIS_GIT_EXTENSION_DLL / LAPIS_DEV_EXTENSION_HOST"
        );
        eprintln!("git 拡張の e2e fixture が無いため、この環境では実 git を実行しません");
    }
    resolved
}

fn resolve_fixture() -> Option<(PathBuf, PathBuf)> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return None;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let resolve = |name: &str| {
        let value = std::env::var_os(name)?;
        let path = root.join(value);
        path.is_file().then_some(path)
    };
    Some((
        resolve("LAPIS_GIT_EXTENSION_DLL")?,
        resolve("LAPIS_DEV_EXTENSION_HOST")?,
    ))
}

/// 署名済みの git 拡張 package を作る。native image は信頼済み鍵の署名が必要なため署名する。
fn write_git_package(directory: &Path, image: &[u8], key: &SigningKey) -> PathBuf {
    let manifest = serde_json::json!({
        "schema": 2,
        "kind": "extension",
        "id": "snowfairy.git",
        "version": "1.0.0",
        "requires": [
            {"contract": "snowfairy.extension", "minimum": "1.0.0", "maximum": "1.0.0"},
            {"contract": "snowfairy.extension.lifecycle", "minimum": "1.0.0", "maximum": "1.0.0"},
            {"contract": "snowfairy.extension.dispatch", "minimum": "1.0.0", "maximum": "1.0.0"},
            {"contract": "snowfairy.extension.native-abi", "minimum": "1.0.0", "maximum": "1.0.0"},
            {"contract": "snowfairy.extension.paths", "minimum": "1.0.0", "maximum": "1.0.0"},
        ],
        "capabilities": [
            {"id": "workspace.git.read", "version": "1.0.0"},
            {"id": "workspace.git.write", "version": "1.0.0"},
        ],
        "dispatch": {
            "default": "workspace.git.write",
            "operations": {
                "git.v1.repositories": "workspace.git.read",
                "git.v1.status": "workspace.git.read",
                "git.v1.diff": "workspace.git.read",
                "git.v1.worktrees": "workspace.git.read",
                "git.v1.worktree": "workspace.git.read",
                "git.v1.action": "workspace.git.write",
                "git.v1.create_worktree": "workspace.git.write",
                "git.v1.import_file": "workspace.git.write",
                "git.v1.discard_worktree": "workspace.git.write",
                "host.path.v1.resolve": "workspace.git.read"
            },
            "payload_capabilities": [
                {
                    "operation": "git.v1.action",
                    "pointer": "/request/action/action",
                    "values": ["diff", "history", "branches", "stashes"],
                    "capability": "workspace.git.read"
                }
            ],
            "resource_fields": {"git.v1.discard_worktree": "worktree_id"}
        },
        "files": [{
            "path": "native/windows-x86_64.dll",
            "sha256": format!("{:x}", sha2::Sha256::digest(image)),
        }],
        "key_id": TEST_KEY_ID,
    });
    // 署名対象は signature を除いた manifest の正規化 bytes（key 順・区切り固定）。
    let signature = key.sign(&serde_json::to_vec(&manifest).unwrap());
    let manifest = serde_json::json!({
        "schema": manifest["schema"],
        "kind": manifest["kind"],
        "id": manifest["id"],
        "version": manifest["version"],
        "requires": manifest["requires"],
        "capabilities": manifest["capabilities"],
        "dispatch": manifest["dispatch"],
        "files": manifest["files"],
        "key_id": manifest["key_id"],
        "signature": STANDARD.encode(signature.to_bytes()),
    });
    let path = directory.join("snowfairy-git.snowfairy");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("manifest.json", options).unwrap();
    zip.write_all(&serde_json::to_vec(&manifest).unwrap())
        .unwrap();
    zip.start_file("native/windows-x86_64.dll", options)
        .unwrap();
    zip.write_all(image).unwrap();
    zip.finish().unwrap();
    path
}

fn git_output(root: &Path, args: &[&str]) -> std::process::Output {
    let mut command = std::process::Command::new("git");
    command.current_dir(root).args(args);
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_PREFIX",
    ] {
        command.env_remove(name);
    }
    if let Some(parent) = root.parent() {
        command.env("GIT_CEILING_DIRECTORIES", parent);
    }
    command.output().unwrap()
}

pub(super) fn git(root: &Path, args: &[&str]) {
    let output = git_output(root, args);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Git が列挙する Worktree の作業ディレクトリ。拡張の応答とは独立に作られた実際の path。
pub(super) fn worktree_paths(repository: &Path) -> Vec<PathBuf> {
    let output = git_output(repository, &["worktree", "list", "--porcelain"]);
    assert!(
        output.status.success(),
        "worktree list: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .map(|path| PathBuf::from(path).canonicalize().unwrap())
        .collect()
}

/// 拡張ホストが git 拡張を active にするまで待つ。
fn wait_for_git_extension(host: &BackendHost) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match host.extension_host_status() {
            Some(sf_host_extension_runtime::supervisor::SupervisorStatus::Running {
                active,
                failed,
                ..
            }) => {
                assert!(failed.is_empty(), "git 拡張の起動に失敗: {failed:?}");
                assert!(
                    active.iter().any(|id| id == "snowfairy.git"),
                    "active: {active:?}"
                );
                return;
            }
            Some(sf_host_extension_runtime::supervisor::SupervisorStatus::Stopped { reason }) => {
                panic!("拡張ホストが停止しました: {reason}")
            }
            _ => {}
        }
        assert!(Instant::now() < deadline, "git 拡張の起動がタイムアウト");
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub(super) fn approve(host: &BackendHost, capability: &str) {
    let listed = host.extension_capabilities("snowfairy.git").unwrap();
    let capability_entry = listed
        .capabilities
        .iter()
        .find(|entry| entry.id == capability)
        .unwrap_or_else(|| panic!("能力が宣言されていません: {capability}"));
    assert!(
        capability_entry.supported,
        "git 能力はこの Host で提供される: {capability_entry:?}"
    );
    host.set_extension_capability(&sf_protocol::wire::HostExtensionSetCapabilityRequest {
        id: "snowfairy.git".to_owned(),
        manifest_digest: listed.manifest_digest.clone(),
        capability: capability.to_owned(),
        version: capability_entry.version.clone(),
        approved: true,
    })
    .unwrap();
}

/// 署名済み git 拡張を導入し、起動して active になるまで待つ Host を作る。
pub(super) fn installed_git_host(dll: &Path) -> (tempfile::TempDir, BackendHost) {
    let image = std::fs::read(dll).unwrap();
    assert!(
        image.len() <= 8 * 1024 * 1024,
        "native image が上限を超える"
    );
    let state = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[42; 32]);
    let extensions_dir = state.path().join("extensions");
    std::fs::create_dir_all(&extensions_dir).unwrap();
    std::fs::write(
        extensions_dir.join("trusted-keys.json"),
        serde_json::to_vec(&serde_json::json!({
            "schema": 1,
            "keys": { TEST_KEY_ID: STANDARD.encode(key.verifying_key().to_bytes()) },
        }))
        .unwrap(),
    )
    .unwrap();
    let package = write_git_package(state.path(), &image, &key);
    let installer =
        BackendHost::start_development_with_state_directory(state.path().to_owned()).unwrap();
    let outcome = installer.install_extension(&package, true).unwrap();
    assert!(outcome.is_installed(), "install outcome: {outcome:?}");
    drop(installer);
    let host =
        BackendHost::start_development_with_state_directory(state.path().to_owned()).unwrap();
    wait_for_git_extension(&host);
    assert!(
        host.extension_startup_errors().is_empty(),
        "{:?}",
        host.extension_startup_errors()
    );
    (state, host)
}
