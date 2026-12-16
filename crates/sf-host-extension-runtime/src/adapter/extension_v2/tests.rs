//! `extension_v2` の単体テスト。
//!
//! 実プロセスの起動は `crates/sf-extension-worker` の `tests/v2.rs` が担う。ここでは
//! 起動指定の検証と、台帳への登録規則（`sf.target` 宣言の有無、起動失敗の分離）を見る。

use std::sync::{Arc, Mutex};

use sf_extension_api::v2::{MethodEffect, MethodScope, MethodSpec, target::TargetStatus};

use super::*;
use crate::adapter::extension_targets::TargetTransport;
use crate::adapter::extension_targets::mock::MockTarget;

fn sidecar(executable: &str) -> Vec<u8> {
    serde_json::json!({
        "schema": 1,
        "extension": "dev.example.sandbox",
        "executable": executable,
        "args": ["--serve"],
    })
    .to_string()
    .into_bytes()
}

#[test]
fn valid_sidecar_resolves_the_executable_inside_the_package() {
    let launch = parse_sidecar("dev.example.sandbox", &sidecar("bin/sandbox")).unwrap();
    assert_eq!(launch.id, "dev.example.sandbox");
    assert_eq!(
        launch.executable,
        PathBuf::from("bin").join("sandbox"),
        "package 内の相対 path のまま渡す"
    );
    assert_eq!(launch.args, vec!["--serve"]);
}

#[test]
fn sidecar_without_args_is_valid() {
    let bytes = serde_json::json!({
        "schema": 1,
        "extension": "dev.example.sandbox",
        "executable": "extension",
    })
    .to_string()
    .into_bytes();
    let launch = parse_sidecar("dev.example.sandbox", &bytes).unwrap();
    assert!(launch.args.is_empty());
}

#[test]
fn sidecar_rejects_schema_id_and_executable_mismatches() {
    let id = "dev.example.sandbox";
    // schema の欠落・不一致。
    assert!(parse_sidecar(id, b"{}").is_err());
    assert!(
        parse_sidecar(
            id,
            &serde_json::json!({"schema": 2, "extension": id, "executable": "bin/x"})
                .to_string()
                .into_bytes()
        )
        .is_err()
    );
    // 別拡張の指定・実行ファイルの欠落。
    assert!(
        parse_sidecar(
            id,
            &serde_json::json!({"schema": 1, "extension": "dev.example.other", "executable": "bin/x"})
                .to_string()
                .into_bytes()
        )
        .is_err()
    );
    assert!(
        parse_sidecar(
            id,
            &serde_json::json!({"schema": 1, "extension": id})
                .to_string()
                .into_bytes()
        )
        .is_err()
    );
    // JSON でない・大きすぎる。
    assert!(parse_sidecar(id, b"not json").is_err());
    assert!(parse_sidecar(id, &vec![b'x'; MAX_SIDECAR_BYTES + 1]).is_err());
}

#[test]
fn executable_must_stay_inside_the_package() {
    let id = "dev.example.sandbox";
    for bad in [
        "",
        "/bin/sandbox",
        "../escape",
        "bin/../../escape",
        "C:\\Windows\\sandbox.exe",
        "\\\\server\\share",
    ] {
        assert!(
            parse_sidecar(id, &sidecar(bad)).is_err(),
            "{bad:?} は package の外に出られる"
        );
    }
}

#[test]
fn sidecar_rejects_too_many_or_invalid_args() {
    let id = "dev.example.sandbox";
    let many: Vec<String> = (0..MAX_SIDECAR_ARGS + 1)
        .map(|i| format!("--arg{i}"))
        .collect();
    assert!(
        parse_sidecar(
            id,
            &serde_json::json!({"schema": 1, "extension": id, "executable": "bin/x", "args": many})
                .to_string()
                .into_bytes()
        )
        .is_err()
    );
    assert!(
        parse_sidecar(
            id,
            &serde_json::json!({"schema": 1, "extension": id, "executable": "bin/x", "args": [42]})
                .to_string()
                .into_bytes()
        )
        .is_err()
    );
}

fn capabilities_with_target() -> CapabilityVersions {
    let mut versions = CapabilityVersions::new();
    versions.insert("sf.target", "1.0").unwrap();
    versions
}

fn catalog_with(method: &str, effect: MethodEffect) -> MethodCatalog {
    let mut catalog = MethodCatalog::new();
    let scope = MethodScope::extension("dev.example.sandbox").unwrap();
    catalog
        .insert(
            &scope,
            MethodSpec::new(
                method,
                effect,
                serde_json::json!({"type": "object"}),
                serde_json::json!({"type": "object"}),
                "test",
            ),
        )
        .unwrap();
    catalog
}

fn mock_box(targets: &[(&str, TargetStatus)]) -> Box<dyn TargetTransport> {
    let (transport, _) = MockTarget::new(targets);
    Box::new(transport)
}

/// `sf.target` を宣言する拡張は台帳へ載り、独自メソッドは効果付きで残る。
#[test]
fn target_capable_extensions_are_attached_and_methods_recorded() {
    let router = Arc::new(Mutex::new(TargetRouter::new()));
    let methods = V2Methods::new();
    let attached = register_extension(
        &router,
        &methods,
        "dev.example.sandbox",
        &capabilities_with_target(),
        catalog_with("dev.example.sandbox.run", MethodEffect::Write),
        mock_box(&[("sandbox-1", TargetStatus::Ready)]),
    )
    .unwrap();
    assert!(attached);
    assert_eq!(
        router.lock().unwrap().provider_of("sandbox-1"),
        Some("dev.example.sandbox")
    );
    assert_eq!(
        methods.effect("dev.example.sandbox", "dev.example.sandbox.run"),
        Some(MethodEffect::Write)
    );
    assert_eq!(
        methods.effect("dev.example.sandbox", "dev.example.sandbox.unknown"),
        None
    );
}

/// `sf.target` を宣言しない拡張は台帳へ載らず、パネルの提供元としてだけ残る。
#[test]
fn extensions_without_targets_are_kept_for_panels_only() {
    let router = Arc::new(Mutex::new(TargetRouter::new()));
    let methods = V2Methods::new();
    let attached = register_extension(
        &router,
        &methods,
        "dev.example.sandbox",
        &CapabilityVersions::new(),
        catalog_with("dev.example.sandbox.run", MethodEffect::Read),
        mock_box(&[("sandbox-1", TargetStatus::Ready)]),
    )
    .unwrap();
    assert!(!attached);
    assert!(router.lock().unwrap().provider_of("sandbox-1").is_none());
    assert_eq!(
        methods.effect("dev.example.sandbox", "dev.example.sandbox.run"),
        Some(MethodEffect::Read)
    );
}

/// 存在しない実行ファイルは起動に失敗し、他の拡張の接続を止めない。
#[test]
fn launch_failures_are_isolated_per_extension() {
    let router = Arc::new(Mutex::new(TargetRouter::new()));
    let methods = V2Methods::new();
    let missing = V2Launch::new(
        "dev.example.missing",
        PathBuf::from("no-such-extension-binary"),
    );
    let failures = connect_all(&router, &methods, vec![missing]);
    assert_eq!(failures.len(), 1);
    let message = &failures["dev.example.missing"];
    assert!(!message.is_empty(), "理由を残す");
}
