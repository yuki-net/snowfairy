//! Client 向けの実行ターゲット一覧・選択の単体テスト。

use std::sync::{Arc, Mutex};

use sf_extension_api::v2::target::TargetStatus;
use sf_protocol::wire::{
    ResponseBody, WorkspaceId, WorkspaceTargetStatus, WorkspaceTargetsListRequest,
    WorkspaceTargetsResponse, WorkspaceTargetsSelectRequest,
};

use super::*;
use crate::adapter::extension_targets::mock::MockTarget;

fn workspace() -> WorkspaceId {
    WorkspaceId::try_new("workspace-1").unwrap()
}

/// 拡張 1 つを接続した台帳。ローカル実行も選択肢に入っている。
fn targets_with_extension() -> Arc<Mutex<TargetRouter>> {
    let (transport, _) = MockTarget::new(&[
        ("sandbox-1", TargetStatus::Ready),
        ("sandbox-2", TargetStatus::Stopped),
    ]);
    let mut router = TargetRouter::new();
    router
        .attach("dev.example.sandbox", Box::new(transport))
        .expect("targets are listed");
    Arc::new(Mutex::new(router))
}

fn listed(body: ResponseBody) -> WorkspaceTargetsResponse {
    match body {
        ResponseBody::WorkspaceTargets(response)
        | ResponseBody::WorkspaceTargetsSelect(response) => response,
        other => panic!("unexpected response: {other:?}"),
    }
}

#[test]
fn the_list_shows_the_local_target_first_and_marks_the_selection() {
    let targets = targets_with_extension();
    let response = listed(list(
        &targets,
        &workspace(),
        WorkspaceTargetsListRequest {
            workspace_id: workspace(),
        },
    ));
    assert_eq!(response.workspace_id, workspace());
    let ids: Vec<&str> = response
        .targets
        .iter()
        .map(|target| target.id.as_str())
        .collect();
    assert_eq!(ids, vec!["local", "sandbox-1", "sandbox-2"]);
    assert_eq!(response.selected(), Some("local"));
    // ローカル実行は拡張を持たず、常に使える。
    assert_eq!(response.targets[0].extension, None);
    assert_eq!(response.targets[0].status, WorkspaceTargetStatus::Ready);
    // 拡張のターゲットは提供元を持つ。
    assert_eq!(
        response.targets[1].extension.as_deref(),
        Some("dev.example.sandbox")
    );
    assert_eq!(response.targets[2].status, WorkspaceTargetStatus::Stopped);
}

#[test]
fn selecting_a_target_returns_the_updated_list() {
    let targets = targets_with_extension();
    let response = listed(select(
        &targets,
        &workspace(),
        WorkspaceTargetsSelectRequest {
            workspace_id: workspace(),
            target_id: "sandbox-1".to_owned(),
        },
    ));
    assert_eq!(response.selected(), Some("sandbox-1"));
    // 台帳にも反映されている。
    assert_eq!(
        targets.lock().unwrap().selected(workspace().as_str()),
        "sandbox-1"
    );
}

#[test]
fn selecting_an_unknown_or_stopped_target_is_rejected() {
    let targets = targets_with_extension();
    for target_id in ["unknown", "sandbox-2"] {
        let body = select(
            &targets,
            &workspace(),
            WorkspaceTargetsSelectRequest {
                workspace_id: workspace(),
                target_id: target_id.to_owned(),
            },
        );
        match body {
            ResponseBody::Error(error) => {
                assert_eq!(
                    error.code.as_str(),
                    sf_protocol::wire::INVALID_REQUEST,
                    "{target_id}"
                );
                assert!(
                    error
                        .detail
                        .as_deref()
                        .is_some_and(|detail| !detail.is_empty()),
                    "{target_id}: 理由を返す"
                );
            }
            other => panic!("unexpected response: {other:?}"),
        }
    }
    // 拒否しても選択はローカルのまま。
    assert_eq!(
        targets.lock().unwrap().selected(workspace().as_str()),
        "local"
    );
}

#[test]
fn a_request_for_another_workspace_is_refused() {
    let targets = targets_with_extension();
    let other = WorkspaceId::try_new("workspace-2").unwrap();
    for body in [
        list(
            &targets,
            &workspace(),
            WorkspaceTargetsListRequest {
                workspace_id: other.clone(),
            },
        ),
        select(
            &targets,
            &workspace(),
            WorkspaceTargetsSelectRequest {
                workspace_id: other.clone(),
                target_id: "sandbox-1".to_owned(),
            },
        ),
    ] {
        match body {
            ResponseBody::Error(error) => {
                assert_eq!(error.code.as_str(), sf_protocol::wire::WORKSPACE_MISMATCH)
            }
            other => panic!("unexpected response: {other:?}"),
        }
    }
}

/// 接続の切れた拡張のターゲットは、一覧に出す前に落とす。
#[test]
fn closed_connections_are_not_listed() {
    let (mut transport, _) = MockTarget::new(&[("sandbox-1", TargetStatus::Ready)]);
    transport.closed = true;
    let mut router = TargetRouter::new();
    router
        .attach("dev.example.sandbox", Box::new(transport))
        .expect("targets are listed");
    let targets = Arc::new(Mutex::new(router));
    let response = listed(list(
        &targets,
        &workspace(),
        WorkspaceTargetsListRequest {
            workspace_id: workspace(),
        },
    ));
    let ids: Vec<&str> = response
        .targets
        .iter()
        .map(|target| target.id.as_str())
        .collect();
    assert_eq!(ids, vec!["local"]);
}
