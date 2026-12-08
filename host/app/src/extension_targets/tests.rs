//! レジストリと振り分けの単体テスト。
//!
//! 実プロセスの起動は `host/extension-runtime` の `tests/v2.rs` が担う。ここでは
//! 振り分けの規則だけを見るため、拡張の応答を [`MockTransport`] で差し替える。

use std::sync::{Arc, Mutex};

use host_extension_runtime::v2::HostMethodHandler;
use protocol_extension_api::v2::{
    INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, RpcNotification, target,
};
use serde_json::{Value, json};

use super::*;

/// 拡張へ送った (method, params) の記録。
type CallLog = Arc<Mutex<Vec<(String, Value)>>>;

/// 拡張の代わりに `sf.target.*` へ決まった形で応答する。
struct MockTransport {
    targets: Vec<protocol_extension_api::v2::target::TargetDescriptor>,
    closed: bool,
    calls: CallLog,
}

impl MockTransport {
    fn new(targets: &[(&str, &str)]) -> (Self, CallLog) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let targets = targets
            .iter()
            .map(
                |(id, status)| protocol_extension_api::v2::target::TargetDescriptor {
                    target_id: (*id).to_owned(),
                    label: (*id).to_owned(),
                    kind: "sandbox".to_owned(),
                    status: match *status {
                        "ready" => protocol_extension_api::v2::target::TargetStatus::Ready,
                        "stopped" => protocol_extension_api::v2::target::TargetStatus::Stopped,
                        _ => protocol_extension_api::v2::target::TargetStatus::Starting,
                    },
                },
            )
            .collect();
        (
            Self {
                targets,
                closed: false,
                calls: Arc::clone(&calls),
            },
            calls,
        )
    }
}

impl TargetTransport for MockTransport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), params.clone()));
        let target_id = params
            .get("targetId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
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
                self.targets.retain(|target| target.target_id != target_id);
                Ok(json!({}))
            }
            target::STATUS_METHOD => Ok(json!({ "status": "ready" })),
            target::PORTS_METHOD => Ok(json!({
                "ports": [{ "port": 3000, "protocol": "tcp", "address": "127.0.0.1" }]
            })),
            target::EXEC_START_METHOD => Ok(json!({ "execId": "exec-1" })),
            target::EXEC_CANCEL_METHOD => Ok(json!({})),
            target::TERM_OPEN_METHOD => Ok(json!({ "terminalId": "term-1" })),
            target::TERM_INPUT_METHOD
            | target::TERM_RESIZE_METHOD
            | target::TERM_CLOSE_METHOD
            | target::FS_WRITE_METHOD => Ok(json!({})),
            target::FS_READ_METHOD => Ok(json!({ "path": "src/main.rs", "bytesBase64": "aGk=" })),
            target::GIT_STATUS_METHOD => Ok(json!({
                "entries": [{ "path": "src/main.rs", "index": "M", "worktree": " " }]
            })),
            target::GIT_DIFF_METHOD => Ok(json!({ "patch": "diff --git a/x b/x" })),
            other => Err(format!("mock has no method {other}")),
        }
    }

    fn drain(&mut self, _timeout: std::time::Duration) -> Result<Vec<RpcNotification>, String> {
        Ok(Vec::new())
    }

    fn is_closed(&mut self) -> bool {
        self.closed
    }
}

fn router_with_extension() -> (TargetRouter, CallLog) {
    let mut router = TargetRouter::new();
    let (transport, calls) =
        MockTransport::new(&[("sandbox-1", "ready"), ("sandbox-2", "stopped")]);
    router
        .attach("dev.example.sandbox", Box::new(transport))
        .expect("targets are listed");
    (router, calls)
}

fn called_methods(calls: &CallLog) -> Vec<String> {
    calls
        .lock()
        .unwrap()
        .iter()
        .map(|(method, _)| method.clone())
        .collect()
}

#[test]
fn attaching_an_extension_publishes_its_targets_after_the_local_one() {
    let (router, _) = router_with_extension();
    let catalog = router.catalog();
    let ids: Vec<&str> = catalog
        .iter()
        .map(|entry| entry.target.target_id.as_str())
        .collect();
    assert_eq!(ids, vec![LOCAL_TARGET_ID, "sandbox-1", "sandbox-2"]);
    assert_eq!(catalog[0].extension, None, "ローカル実行は提供元を持たない");
    assert_eq!(catalog[1].extension.as_deref(), Some("dev.example.sandbox"));
    assert_eq!(router.provider_of("sandbox-1"), Some("dev.example.sandbox"));
    assert_eq!(router.provider_of(LOCAL_TARGET_ID), None);
    assert_eq!(router.provider_of("unknown"), None);
    // 既定はローカル実行。
    assert_eq!(router.route("workspace-1"), TargetRoute::Local);
    assert_eq!(router.selected("workspace-1"), LOCAL_TARGET_ID);
}

#[test]
fn selecting_a_target_routes_every_operation_to_its_extension() {
    let (mut router, calls) = router_with_extension();
    router.select("workspace-1", "sandbox-1").unwrap();
    assert_eq!(
        router.route("workspace-1"),
        TargetRoute::Extension("dev.example.sandbox".to_owned())
    );
    // Workspace ごとに独立している。
    assert_eq!(router.route("workspace-2"), TargetRoute::Local);

    let ports = router.ports("sandbox-1").unwrap();
    assert_eq!(ports[0].port, 3000);
    assert_eq!(
        router.status("sandbox-1").unwrap(),
        protocol_extension_api::v2::target::TargetStatus::Ready
    );

    let exec_id = router
        .exec_start(protocol_extension_api::v2::target::TargetExecStartParams {
            target_id: "sandbox-1".to_owned(),
            program: "cargo".to_owned(),
            args: vec!["test".to_owned()],
            cwd: None,
        })
        .unwrap();
    assert_eq!(exec_id, "exec-1");
    router.exec_cancel("sandbox-1", &exec_id).unwrap();

    let terminal_id = router
        .term_open(protocol_extension_api::v2::target::TargetTermOpenParams {
            target_id: "sandbox-1".to_owned(),
            cwd: None,
            columns: 80,
            rows: 24,
        })
        .unwrap();
    assert_eq!(terminal_id, "term-1");
    router
        .term_input(protocol_extension_api::v2::target::TargetTermInputParams {
            target_id: "sandbox-1".to_owned(),
            terminal_id: terminal_id.clone(),
            data: "ls\r".to_owned(),
        })
        .unwrap();
    router
        .term_resize(protocol_extension_api::v2::target::TargetTermResizeParams {
            target_id: "sandbox-1".to_owned(),
            terminal_id: terminal_id.clone(),
            columns: 120,
            rows: 40,
        })
        .unwrap();
    router.term_close("sandbox-1", &terminal_id).unwrap();

    let file = router.fs_read("sandbox-1", "src/main.rs").unwrap();
    assert_eq!(file.bytes_base64, "aGk=");
    router.fs_write("sandbox-1", "src/main.rs", "aGk=").unwrap();

    let status = router.git_status("sandbox-1", None).unwrap();
    assert_eq!(status.entries[0].index, "M");
    let diff = router.git_diff("sandbox-1", None, true).unwrap();
    assert!(diff.patch.starts_with("diff --git"));

    let methods = called_methods(&calls);
    assert_eq!(
        methods,
        vec![
            // attach が提供ターゲットを取得する。
            target::LIST_METHOD,
            target::PORTS_METHOD,
            target::STATUS_METHOD,
            target::EXEC_START_METHOD,
            target::EXEC_CANCEL_METHOD,
            target::TERM_OPEN_METHOD,
            target::TERM_INPUT_METHOD,
            target::TERM_RESIZE_METHOD,
            target::TERM_CLOSE_METHOD,
            target::FS_READ_METHOD,
            target::FS_WRITE_METHOD,
            target::GIT_STATUS_METHOD,
            target::GIT_DIFF_METHOD,
        ]
    );
    // 対象に紐付く操作の params には必ず targetId が入る。
    for (method, params) in calls.lock().unwrap().iter() {
        if method == target::LIST_METHOD {
            continue;
        }
        assert_eq!(
            params.get("targetId").and_then(Value::as_str),
            Some("sandbox-1"),
            "{method}"
        );
    }
}

#[test]
fn creating_a_target_refreshes_the_catalog() {
    let (mut router, _) = router_with_extension();
    let created = router.create("sandbox", Some("work")).unwrap();
    assert_eq!(created.target_id, "created-1");
    assert!(
        router
            .catalog()
            .iter()
            .any(|entry| entry.target.target_id == "created-1")
    );
    router.select("workspace-1", "created-1").unwrap();
    assert_eq!(
        router.route("workspace-1"),
        TargetRoute::Extension("dev.example.sandbox".to_owned())
    );
}

#[test]
fn destroying_a_target_removes_it_and_resets_the_selection() {
    let (mut router, _) = router_with_extension();
    router.select("workspace-1", "sandbox-1").unwrap();
    router.destroy("sandbox-1").unwrap();
    assert!(router.provider_of("sandbox-1").is_none());
    // 消えたターゲットが選択に残ると、次の実行だけが失敗する。
    assert_eq!(router.route("workspace-1"), TargetRoute::Local);
}

/// 接続が切れた拡張のターゲットは選択肢から落ち、選択もローカルへ戻る。
#[test]
fn closed_connections_are_purged_and_the_selection_falls_back_to_local() {
    let mut router = TargetRouter::new();
    let (mut transport, _) = MockTransport::new(&[("sandbox-1", "ready")]);
    transport.closed = true;
    router
        .attach("dev.example.sandbox", Box::new(transport))
        .expect("attach lists targets once");
    router.select("workspace-1", "sandbox-1").unwrap();
    // 一覧取得の時点では閉じていない扱いなので、状態を立て直してから purge する。
    let purged = router.purge_closed();
    assert_eq!(purged, vec!["dev.example.sandbox".to_owned()]);
    assert!(router.provider_of("sandbox-1").is_none());
    assert_eq!(router.route("workspace-1"), TargetRoute::Local);
    assert_eq!(router.catalog().len(), 1, "ローカル実行だけが残る");
    // 同じ拡張を二度落としても壊れない。
    assert!(router.purge_closed().is_empty());
}

#[test]
fn selecting_an_unknown_or_unready_target_is_refused() {
    let (mut router, _) = router_with_extension();
    assert!(router.select("workspace-1", "unknown").is_err());
    // 停止中のターゲットは一覧には残すが選択できない。
    assert!(router.select("workspace-1", "sandbox-2").is_err());
    assert_eq!(router.selected("workspace-1"), LOCAL_TARGET_ID);
    // ローカルへ戻す操作は常に成功する。
    router.select("workspace-1", LOCAL_TARGET_ID).unwrap();
}

#[test]
fn extension_calls_are_relayed_to_the_provider() {
    let (router, calls) = router_with_extension();
    let routes = TargetHostRoutes::new(Arc::new(Mutex::new(router)));

    let listed = routes
        .call("dev.example.agent", target::LIST_METHOD, None)
        .unwrap();
    assert_eq!(listed["targets"][1]["targetId"], json!("sandbox-1"));

    let ports = routes
        .call(
            "dev.example.agent",
            target::PORTS_METHOD,
            Some(&json!({ "targetId": "sandbox-1" })),
        )
        .unwrap();
    assert_eq!(ports["ports"][0]["port"], json!(3000));
    assert_eq!(
        called_methods(&calls),
        vec![target::LIST_METHOD, target::PORTS_METHOD]
    );

    // 標準契約以外は Host の担当ではない。
    let error = routes
        .call("dev.example.agent", "sf.files.read", None)
        .unwrap_err();
    assert_eq!(error.code, METHOD_NOT_FOUND);

    // targetId の無い操作は params 不正。
    let error = routes
        .call("dev.example.agent", target::PORTS_METHOD, Some(&json!({})))
        .unwrap_err();
    assert_eq!(error.code, INVALID_PARAMS);
}

/// 呼び出し元の拡張自身へ中継すると、同じ接続の応答を待ち合って止まる。
#[test]
fn an_extension_cannot_relay_a_call_to_its_own_target() {
    let (router, _) = router_with_extension();
    let routes = TargetHostRoutes::new(Arc::new(Mutex::new(router)));
    let error = routes
        .call(
            "dev.example.sandbox",
            target::PORTS_METHOD,
            Some(&json!({ "targetId": "sandbox-1" })),
        )
        .unwrap_err();
    assert_eq!(error.code, INTERNAL_ERROR);
    assert!(error.message.contains("itself"));
}

#[test]
fn unknown_and_local_targets_are_refused_for_relaying() {
    let (router, _) = router_with_extension();
    let routes = TargetHostRoutes::new(Arc::new(Mutex::new(router)));
    let local = routes
        .call(
            "dev.example.agent",
            target::PORTS_METHOD,
            Some(&json!({ "targetId": LOCAL_TARGET_ID })),
        )
        .unwrap_err();
    assert_eq!(local.code, INTERNAL_ERROR);
    let unknown = routes
        .call(
            "dev.example.agent",
            target::PORTS_METHOD,
            Some(&json!({ "targetId": "unknown" })),
        )
        .unwrap_err();
    assert_eq!(unknown.code, INTERNAL_ERROR);
}
