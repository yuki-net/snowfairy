//! 作成・破棄・ファイル・port 振り分けの単体テスト。
//!
//! ローカル実行は一時 directory を使い、拡張側は共有の [`MockTarget`] で
//! 応答を固定する。

use std::sync::{Arc, Mutex};

use sf_extension_api::v2::target::TargetStatus;
use sf_protocol::wire::{
    ResponseBody, WorkspaceId, WorkspaceTargetsCreateRequest, WorkspaceTargetsDestroyRequest,
    WorkspaceTargetsFsReadRequest, WorkspaceTargetsFsWriteRequest, WorkspaceTargetsPortsRequest,
};

use super::*;
use crate::adapter::extension_targets::TargetRouter;
use crate::adapter::extension_targets::mock::MockTarget;

fn workspace() -> WorkspaceId {
    WorkspaceId::try_new("workspace-1").unwrap()
}

fn local_only() -> Arc<Mutex<TargetRouter>> {
    Arc::new(Mutex::new(TargetRouter::new()))
}

fn with_extension() -> Arc<Mutex<TargetRouter>> {
    let (transport, _) = MockTarget::new(&[("sandbox-1", TargetStatus::Ready)]);
    let mut router = TargetRouter::new();
    router
        .attach("dev.example.sandbox", Box::new(transport))
        .unwrap();
    Arc::new(Mutex::new(router))
}

#[test]
fn local_fs_read_and_write_stay_inside_the_workspace() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("note.txt"), b"hello").unwrap();
    let targets = local_only();

    let body = fs_read(
        &targets,
        Some(root.path()),
        &workspace(),
        WorkspaceTargetsFsReadRequest {
            workspace_id: workspace(),
            path: "note.txt".to_owned(),
        },
    );
    let ResponseBody::WorkspaceTargetsFsRead(response) = body else {
        panic!("unexpected response: {body:?}");
    };
    assert_eq!(response.path, "note.txt");

    let body = fs_write(
        &targets,
        Some(root.path()),
        &workspace(),
        WorkspaceTargetsFsWriteRequest {
            workspace_id: workspace(),
            path: "sub/copy.txt".to_owned(),
            bytes_base64: crate::adapter::extension_targets::exec::encode_base64(b"copy"),
        },
    );
    // 親 directory が無い書き込みは拒否する（存在しない場所を作らない）。
    let ResponseBody::Error(_) = body else {
        panic!("expected an error, got {body:?}");
    };

    std::fs::create_dir(root.path().join("sub")).unwrap();
    let body = fs_write(
        &targets,
        Some(root.path()),
        &workspace(),
        WorkspaceTargetsFsWriteRequest {
            workspace_id: workspace(),
            path: "sub/copy.txt".to_owned(),
            bytes_base64: crate::adapter::extension_targets::exec::encode_base64(b"copy"),
        },
    );
    let ResponseBody::WorkspaceTargetsFsWrite(_) = body else {
        panic!("unexpected response: {body:?}");
    };
    assert_eq!(
        std::fs::read(root.path().join("sub/copy.txt")).unwrap(),
        b"copy"
    );

    // 外への脱出は読み書きとも拒否する。
    for path in ["../escape.txt", "/etc/hosts"] {
        let body = fs_read(
            &targets,
            Some(root.path()),
            &workspace(),
            WorkspaceTargetsFsReadRequest {
                workspace_id: workspace(),
                path: path.to_owned(),
            },
        );
        assert!(matches!(body, ResponseBody::Error(_)), "{path}");
    }
}

#[test]
fn extension_fs_and_ports_are_routed_to_the_provider() {
    let targets = with_extension();
    targets
        .lock()
        .unwrap()
        .select("workspace-1", "sandbox-1")
        .unwrap();

    let body = fs_read(
        &targets,
        None,
        &workspace(),
        WorkspaceTargetsFsReadRequest {
            workspace_id: workspace(),
            path: "src/main.rs".to_owned(),
        },
    );
    let ResponseBody::WorkspaceTargetsFsRead(response) = body else {
        panic!("unexpected response: {body:?}");
    };
    assert_eq!(response.bytes_base64, "aGk=");

    let body = ports(
        &targets,
        &workspace(),
        WorkspaceTargetsPortsRequest {
            workspace_id: workspace(),
        },
    );
    let ResponseBody::WorkspaceTargetsPorts(response) = body else {
        panic!("unexpected response: {body:?}");
    };
    assert_eq!(response.ports.len(), 1);
    assert_eq!(response.ports[0].port, 3000);
}

#[test]
fn local_ports_are_empty_and_cannot_be_destroyed() {
    let targets = local_only();
    let body = ports(
        &targets,
        &workspace(),
        WorkspaceTargetsPortsRequest {
            workspace_id: workspace(),
        },
    );
    let ResponseBody::WorkspaceTargetsPorts(response) = body else {
        panic!("unexpected response: {body:?}");
    };
    assert!(response.ports.is_empty());

    let body = destroy(
        &targets,
        &workspace(),
        WorkspaceTargetsDestroyRequest {
            workspace_id: workspace(),
            target_id: "local".to_owned(),
        },
    );
    assert!(matches!(body, ResponseBody::Error(_)));
}

#[test]
fn create_and_destroy_refresh_the_catalog() {
    let targets = with_extension();
    let body = create(
        &targets,
        &workspace(),
        WorkspaceTargetsCreateRequest {
            workspace_id: workspace(),
            kind: "sandbox".to_owned(),
            label: None,
        },
    );
    let ResponseBody::WorkspaceTargetsCreate(response) = body else {
        panic!("unexpected response: {body:?}");
    };
    assert_eq!(response.target.id, "created-1");

    let body = destroy(
        &targets,
        &workspace(),
        WorkspaceTargetsDestroyRequest {
            workspace_id: workspace(),
            target_id: "created-1".to_owned(),
        },
    );
    assert!(matches!(body, ResponseBody::WorkspaceTargetsDestroy(_)));
    assert!(targets.lock().unwrap().provider_of("created-1").is_none());
}
