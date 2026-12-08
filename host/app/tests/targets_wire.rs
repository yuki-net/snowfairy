//! v2 実行ターゲットの QUIC モデル整合を `HostRemoteHandler` 越しに検証する。
//!
//! server も証明書も張らず、handler を直接駆動する。RequestEnvelope → SessionGrant の
//! 認可 → 台帳振り分け → ResponseEnvelope の経路は、QUIC / WebTransport 越しの実接続と
//! 同じ `HostRemoteHandler::handle` を通る。拡張側はテスト内のモック接続で固定する。

mod common;

use std::time::Duration;

use common::{Scope, env, forbidden, grant, handle, runtime};
use host_app::TargetTransport;
use protocol_extension_api::v2::{RpcNotification, target};
use protocol_wire::*;
use serde_json::{Value, json};

/// `sf.target.*` へ決まった形で応答するモック拡張。
struct MockTarget {
    targets: Vec<protocol_extension_api::v2::target::TargetDescriptor>,
    notifications: Vec<RpcNotification>,
}

impl MockTarget {
    fn new() -> Self {
        Self {
            targets: vec![protocol_extension_api::v2::target::TargetDescriptor {
                target_id: "sandbox-1".to_owned(),
                label: "sandbox".to_owned(),
                kind: "sandbox".to_owned(),
                status: protocol_extension_api::v2::target::TargetStatus::Ready,
            }],
            notifications: Vec::new(),
        }
    }
}

impl TargetTransport for MockTarget {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match method {
            target::LIST_METHOD => Ok(json!({ "targets": self.targets })),
            target::CREATE_METHOD => {
                let created = protocol_extension_api::v2::target::TargetDescriptor {
                    target_id: "created-1".to_owned(),
                    label: "created".to_owned(),
                    kind: "sandbox".to_owned(),
                    status: protocol_extension_api::v2::target::TargetStatus::Ready,
                };
                self.targets.push(created.clone());
                Ok(json!({ "target": created }))
            }
            target::DESTROY_METHOD => {
                let target_id = params
                    .get("targetId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                self.targets.retain(|target| target.target_id != target_id);
                Ok(json!({}))
            }
            target::STATUS_METHOD => Ok(json!({ "status": "ready" })),
            target::PORTS_METHOD => Ok(json!({
                "ports": [{ "port": 3000, "protocol": "tcp", "address": "127.0.0.1" }]
            })),
            target::EXEC_START_METHOD => {
                // 開始した実行の出力を通知 queue へ積む。poll で回収される。
                self.notifications.push(RpcNotification::new(
                    target::OUTPUT_NOTIFICATION,
                    Some(json!({
                        "targetId": "sandbox-1",
                        "type": "exec",
                        "execId": "exec-1",
                        "data": "hi"
                    })),
                ));
                self.notifications.push(RpcNotification::new(
                    target::EXITED_NOTIFICATION,
                    Some(json!({
                        "targetId": "sandbox-1",
                        "type": "exec",
                        "execId": "exec-1",
                        "code": 0
                    })),
                ));
                Ok(json!({ "execId": "exec-1" }))
            }
            target::EXEC_CANCEL_METHOD => Ok(json!({})),
            target::TERM_OPEN_METHOD => Ok(json!({ "terminalId": "term-1" })),
            target::TERM_INPUT_METHOD
            | target::TERM_RESIZE_METHOD
            | target::TERM_CLOSE_METHOD
            | target::FS_WRITE_METHOD => Ok(json!({})),
            target::FS_READ_METHOD => Ok(json!({ "path": "src/main.rs", "bytesBase64": "aGk=" })),
            other => Err(format!("mock has no method {other}")),
        }
    }

    fn drain(&mut self, _timeout: Duration) -> Result<Vec<RpcNotification>, String> {
        Ok(std::mem::take(&mut self.notifications))
    }

    fn is_closed(&mut self) -> bool {
        false
    }
}

fn attach(env: &common::Env) {
    env.host()
        .targets()
        .lock()
        .unwrap()
        .attach("dev.example.sandbox", Box::new(MockTarget::new()))
        .unwrap();
}

fn listed(body: ResponseBody) -> WorkspaceTargetsResponse {
    match body {
        ResponseBody::WorkspaceTargets(response) => response,
        ResponseBody::WorkspaceTargetsSelect(response) => response,
        other => panic!("unexpected response: {other:?}"),
    }
}

/// 一覧・選択・作成・破棄・ファイル読み取り・port 取得が、同じ Session・同じ選択状態で
/// Host 越しに動く。Terminal の振り分けが到達可能なことも、同じ台帳で確かめる。
#[test]
fn host_routes_target_operations_through_the_remote_handler() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let (_credential, grant) = grant(
        &env,
        Scope::Owner,
        "owner",
        &host_app::supported_capabilities(),
    );

    // 一覧はローカル実行と拡張のターゲットを載せる。
    let response = listed(handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::WorkspaceTargets(WorkspaceTargetsListRequest {
            workspace_id: env.workspace.clone(),
        }),
    ));
    let ids: Vec<&str> = response
        .targets
        .iter()
        .map(|target| target.id.as_str())
        .collect();
    assert_eq!(ids, vec!["local", "sandbox-1"]);

    // 選択は Workspace ごとに保持される。
    let response = listed(handle(
        &rt,
        &env,
        &grant,
        2,
        RequestBody::WorkspaceTargetsSelect(WorkspaceTargetsSelectRequest {
            workspace_id: env.workspace.clone(),
            target_id: "sandbox-1".to_owned(),
        }),
    ));
    assert_eq!(response.selected(), Some("sandbox-1"));

    // 選択中ターゲットのファイルと port は拡張へ流れる。
    let ResponseBody::WorkspaceTargetsFsRead(read) = handle(
        &rt,
        &env,
        &grant,
        3,
        RequestBody::WorkspaceTargetsFsRead(WorkspaceTargetsFsReadRequest {
            workspace_id: env.workspace.clone(),
            path: "src/main.rs".to_owned(),
        }),
    ) else {
        panic!("fs.read failed");
    };
    assert_eq!(read.bytes_base64, "aGk=");

    let ResponseBody::WorkspaceTargetsPorts(ports) = handle(
        &rt,
        &env,
        &grant,
        4,
        RequestBody::WorkspaceTargetsPorts(WorkspaceTargetsPortsRequest {
            workspace_id: env.workspace.clone(),
        }),
    ) else {
        panic!("ports failed");
    };
    assert_eq!(ports.ports.len(), 1);
    assert_eq!(ports.ports[0].port, 3000);

    // 作成・破棄も同じ台帳に反映される。
    let ResponseBody::WorkspaceTargetsCreate(created) = handle(
        &rt,
        &env,
        &grant,
        5,
        RequestBody::WorkspaceTargetsCreate(WorkspaceTargetsCreateRequest {
            workspace_id: env.workspace.clone(),
            kind: "sandbox".to_owned(),
            label: None,
        }),
    ) else {
        panic!("create failed");
    };
    assert_eq!(created.target.id, "created-1");

    let ResponseBody::WorkspaceTargetsDestroy(_) = handle(
        &rt,
        &env,
        &grant,
        6,
        RequestBody::WorkspaceTargetsDestroy(WorkspaceTargetsDestroyRequest {
            workspace_id: env.workspace.clone(),
            target_id: "created-1".to_owned(),
        }),
    ) else {
        panic!("destroy failed");
    };

    // 拡張側の Terminal も同じ選択で開ける。
    let ResponseBody::Terminal(terminal) = handle(
        &rt,
        &env,
        &grant,
        7,
        RequestBody::Terminal(TerminalRequest::StartProfile {
            workspace_id: env.workspace.clone(),
            cwd: None,
            columns: 80,
            rows: 24,
            profile: None,
        }),
    ) else {
        panic!("terminal start failed");
    };
    let TerminalResponse::Started { id } = terminal else {
        panic!("terminal was not started: {terminal:?}");
    };
    assert!(
        id.as_str().starts_with("target:"),
        "拡張のターゲットで開く: {id:?}"
    );
}

/// 権限の無い Session は選択・作成・実行を使えない。一覧は読み取り専用で通る。
#[test]
fn target_operations_require_their_capabilities() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let requested =
        CapabilitySet::try_new([CapabilityId::try_new(capability::WORKSPACE_SYNC).unwrap()])
            .unwrap();
    let (_credential, grant) = grant(&env, Scope::Workspace, "reader", &requested);

    // 一覧は読み取り専用なので通る。
    let response = listed(handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::WorkspaceTargets(WorkspaceTargetsListRequest {
            workspace_id: env.workspace.clone(),
        }),
    ));
    assert_eq!(response.targets.len(), 2);

    // 選択・作成・実行は権限が足りず拒否される。
    for (number, body) in [
        (
            2,
            RequestBody::WorkspaceTargetsSelect(WorkspaceTargetsSelectRequest {
                workspace_id: env.workspace.clone(),
                target_id: "sandbox-1".to_owned(),
            }),
        ),
        (
            3,
            RequestBody::WorkspaceTargetsCreate(WorkspaceTargetsCreateRequest {
                workspace_id: env.workspace.clone(),
                kind: "sandbox".to_owned(),
                label: None,
            }),
        ),
        (
            4,
            RequestBody::WorkspaceTargetsExecStart(WorkspaceTargetsExecStartRequest {
                workspace_id: env.workspace.clone(),
                program: "cargo".to_owned(),
                args: Vec::new(),
                cwd: None,
            }),
        ),
    ] {
        assert!(
            forbidden(handle(&rt, &env, &grant, number, body)),
            "request {number} must be forbidden"
        );
    }
}

/// 実行の開始・出力・終了が、Host の採番した ID で追える。
#[test]
fn exec_start_poll_and_cancel_flow_through_the_remote_handler() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let (_credential, grant) = grant(
        &env,
        Scope::Owner,
        "owner",
        &host_app::supported_capabilities(),
    );
    let select = handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::WorkspaceTargetsSelect(WorkspaceTargetsSelectRequest {
            workspace_id: env.workspace.clone(),
            target_id: "sandbox-1".to_owned(),
        }),
    );
    assert_eq!(listed(select).selected(), Some("sandbox-1"));

    let ResponseBody::WorkspaceTargetsExecStart(started) = handle(
        &rt,
        &env,
        &grant,
        2,
        RequestBody::WorkspaceTargetsExecStart(WorkspaceTargetsExecStartRequest {
            workspace_id: env.workspace.clone(),
            program: "cargo".to_owned(),
            args: vec!["test".to_owned()],
            cwd: None,
        }),
    ) else {
        panic!("exec.start failed");
    };
    assert!(started.exec_id.starts_with('x'), "Host が採番する");

    let ResponseBody::WorkspaceTargetsExecPoll(polled) = handle(
        &rt,
        &env,
        &grant,
        3,
        RequestBody::WorkspaceTargetsExecPoll(WorkspaceTargetsExecPollRequest {
            workspace_id: env.workspace.clone(),
            exec_id: started.exec_id.clone(),
            offset: 0,
            max_bytes: 1024,
        }),
    ) else {
        panic!("exec.poll failed");
    };
    assert_eq!(polled.exec_id, started.exec_id);
    assert_eq!(polled.exited, Some(0));

    let ResponseBody::WorkspaceTargetsExecCancel(_) = handle(
        &rt,
        &env,
        &grant,
        4,
        RequestBody::WorkspaceTargetsExecCancel(WorkspaceTargetsExecCancelRequest {
            workspace_id: env.workspace.clone(),
            exec_id: started.exec_id,
        }),
    ) else {
        panic!("exec.cancel failed");
    };
}
