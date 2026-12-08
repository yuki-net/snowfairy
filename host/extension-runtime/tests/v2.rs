//! v2 拡張ランタイムの実プロセス検証。
//!
//! ダミー拡張（`src/bin/v2-echo-extension.rs`）を起動し、交渉・双方向呼び出し・
//! 通知・異常終了・子孫回収を確かめる。既存 v1 の経路はこの file では触らない。

use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use host_extension_runtime::v2::{ExtensionLaunch, HostMethodHandler, JsonRpcExtension, LinkError};
use protocol_extension_api::v2::{MethodEffect, RpcError};
use serde_json::{Value, json};

const ECHO_ID: &str = "dev.example.echo";
const PING_METHOD: &str = "dev.example.echo.ping";
const FAIL_METHOD: &str = "dev.example.echo.fail";
const HOST_CALL_METHOD: &str = "dev.example.echo.host";
const NOTIFY_METHOD: &str = "dev.example.echo.notify";
const PROGRESS_NOTIFICATION: &str = "dev.example.echo.progress";

/// Host 側の `sf.*` を提供するテスト用ハンドラ。
struct TestHost {
    calls: Mutex<Vec<(String, String)>>,
}

impl TestHost {
    fn new() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(String, String)> {
        self.calls.lock().unwrap().clone()
    }
}

impl HostMethodHandler for TestHost {
    fn call(
        &self,
        extension: &str,
        method: &str,
        _params: Option<&Value>,
    ) -> Result<Value, RpcError> {
        self.calls
            .lock()
            .unwrap()
            .push((extension.to_owned(), method.to_owned()));
        match method {
            "sf.target.list" => Ok(json!({
                "targets": [{
                    "targetId": "local",
                    "label": "local",
                    "kind": "local",
                    "status": "ready"
                }]
            })),
            other => Err(RpcError::new(
                -32601,
                format!("no such host method: {other}"),
            )),
        }
    }
}

/// テスト用のダミー拡張。
fn echo_extension() -> ExtensionLaunch {
    ExtensionLaunch::new(ECHO_ID, env!("CARGO_BIN_EXE_v2-echo-extension"))
}

fn echo_extension_with(args: &[&str]) -> ExtensionLaunch {
    echo_extension().with_args(args.iter().map(|arg| (*arg).to_owned()))
}

#[test]
fn spawning_negotiates_the_protocol_and_registers_declared_methods() {
    let host = TestHost::new();
    let extension = JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");

    assert_eq!(extension.id(), ECHO_ID);
    assert_eq!(extension.capabilities().get("sf.target"), Some("1.0"));
    assert!(extension.capabilities().implements_target());
    assert_eq!(extension.capabilities().get("sf.ui"), Some("1.0"));
    assert_eq!(extension.effect(PING_METHOD), Some(MethodEffect::Read));
    assert_eq!(extension.effect(FAIL_METHOD), Some(MethodEffect::Write));
    assert_eq!(extension.methods().len(), 6);

    // 独自メソッドは OpenRPC 文書として Client へ渡せる形になっている。
    let document = extension.openrpc();
    assert_eq!(document["openrpc"], json!("1.2.6"));
    let methods = document["methods"].as_array().unwrap();
    assert_eq!(methods.len(), 6);
    assert!(
        methods
            .iter()
            .all(|method| method["x-snowfairy-effect"].is_string())
    );
}

#[test]
fn calls_travel_in_both_directions() {
    let host = TestHost::new();
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");

    // Host → 拡張。
    let echoed = extension
        .call(&host, PING_METHOD, Some(json!({ "hello": "world" })))
        .expect("ping answers");
    assert_eq!(echoed["echo"], json!({ "hello": "world" }));
    assert_eq!(echoed["extensionId"], json!(ECHO_ID));

    // 標準契約（sf.target.*）も拡張が実装していれば同じ経路で呼べる。
    let targets = extension
        .call(&host, "sf.target.list", Some(json!({})))
        .expect("target list answers");
    assert_eq!(targets["targets"][0]["targetId"], json!("echo-1"));

    // 拡張 → Host。Host が認証した呼び出し元 ID がハンドラへ渡る。
    let host_result = extension
        .call(&host, HOST_CALL_METHOD, Some(json!({})))
        .expect("extension calls the host");
    assert_eq!(
        host_result["host"]["targets"][0]["targetId"],
        json!("local")
    );
    assert_eq!(
        host.calls(),
        vec![(ECHO_ID.to_owned(), "sf.target.list".to_owned())]
    );

    extension.shutdown(&host);
}

/// `sf.ui.describe` は設定フォーム・一覧・アクションの宣言を返す。
#[test]
fn ui_describe_declares_a_panel_with_a_form_a_list_and_actions() {
    use protocol_extension_api::v2::ui::DESCRIBE_METHOD;
    let host = TestHost::new();
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");
    let panels = extension
        .call(&host, DESCRIBE_METHOD, Some(json!({})))
        .expect("describe answers");
    let panels = panels["panels"].as_array().unwrap();
    assert_eq!(panels.len(), 1);
    assert_eq!(panels[0]["panel"]["schema"], json!(1));
    assert!(panels[0]["state"].is_object());
    let text = serde_json::to_string(&panels[0]["panel"]).unwrap();
    // 自名前空間のアクションだけを宣言する。
    assert!(text.contains("dev.example.echo.ui.run"));
    assert!(text.contains("dev.example.echo.ui.wipe"));
    assert!(!text.contains("sf."));
    // Host が配る前に通す検証をここでも通ること。
    let panel: protocol_types::extension_ui::PanelUi =
        serde_json::from_value(panels[0]["panel"].clone()).unwrap();
    panel.validate("dev.example.echo").unwrap();
    let state: protocol_types::extension_ui::UiState =
        serde_json::from_value(panels[0]["state"].clone()).unwrap();
    assert!(
        state
            .get("jobs")
            .and_then(protocol_types::extension_ui::UiValue::items)
            .is_some()
    );
    extension.shutdown(&host);
}

#[test]
fn notifications_arrive_while_a_call_is_outstanding() {
    let host = TestHost::new();
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");

    let response = extension
        .call(&host, NOTIFY_METHOD, Some(json!({ "step": 2 })))
        .expect("notify answers");
    assert_eq!(response["notified"], json!(true));

    let notifications = extension.notifications();
    assert_eq!(notifications.len(), 1);
    assert_eq!(notifications[0].method, PROGRESS_NOTIFICATION);
    assert_eq!(
        notifications[0].params.as_ref().unwrap()["data"],
        json!({ "step": 2 })
    );
    // 取り出した後に残らない。
    assert!(extension.notifications().is_empty());
}

#[test]
fn an_extension_error_response_is_surfaced_with_its_code() {
    let host = TestHost::new();
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");
    let error = extension
        .call(&host, FAIL_METHOD, Some(json!({})))
        .expect_err("the dummy fails on purpose");
    match error {
        LinkError::Call(error) => {
            assert_eq!(error.code, -32000);
            assert_eq!(error.message, "echo failed on purpose");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    extension.shutdown(&host);
}

/// 交渉結果が `2.0` でない拡張は接続しない。
#[test]
fn a_wrong_protocol_version_is_rejected() {
    let host = TestHost::new();
    let error = JsonRpcExtension::spawn(&echo_extension_with(&["--wrong-version"]), &host)
        .expect_err("protocol 1.0 must be refused");
    assert!(matches!(error, LinkError::Protocol(_)), "{error:?}");
}

/// 起動前に確定した ID と違う ID を名乗る拡張は接続しない。
#[test]
fn a_mismatched_extension_id_is_rejected() {
    let host = TestHost::new();
    let launch = ExtensionLaunch::new("dev.other.echo", env!("CARGO_BIN_EXE_v2-echo-extension"));
    let error = JsonRpcExtension::spawn(&launch, &host).expect_err("id mismatch must be refused");
    match error {
        LinkError::Protocol(message) => assert!(message.contains("dev.other.echo"), "{message}"),
        other => panic!("unexpected error: {other:?}"),
    }
}

/// 拡張が予約プレフィックス `sf.*` の独自メソッドを宣言しても登録しない。
#[test]
fn reserved_namespace_claims_are_rejected() {
    let host = TestHost::new();
    let error = JsonRpcExtension::spawn(&echo_extension_with(&["--claim-sf-namespace"]), &host)
        .expect_err("sf.* cannot be claimed by an extension");
    match error {
        LinkError::Protocol(message) => assert!(message.contains("reserved"), "{message}"),
        other => panic!("unexpected error: {other:?}"),
    }
}

/// 標準出力へ JSON でない行を書く拡張は、無言で捨てずに parse error として落とす。
#[test]
fn non_json_output_is_a_protocol_error() {
    let host = TestHost::new();
    let error = JsonRpcExtension::spawn(&echo_extension_with(&["--noisy"]), &host)
        .expect_err("plain text on stdout must be refused");
    assert!(matches!(error, LinkError::Protocol(_)), "{error:?}");
}

/// 起動後に落ちた拡張への呼び出しは、待ち続けずに closed として返る。
#[test]
fn an_abnormal_exit_is_detected() {
    let host = TestHost::new();
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension_with(&["--exit-after-init"]), &host)
            .expect("init itself answers before the process dies");
    let error = extension
        .call(&host, PING_METHOD, Some(json!({})))
        .expect_err("the extension is gone");
    assert!(matches!(error, LinkError::Closed(_)), "{error:?}");
    assert!(extension.closed_reason().is_some());
}

/// 拡張が Host の `sf.*` 以外を呼んでも Host は応答しない。
#[test]
fn the_host_rejects_calls_outside_its_namespace() {
    let host = TestHost::new();
    let mut extension = JsonRpcExtension::spawn(
        &echo_extension_with(&["--host-call-method", PING_METHOD]),
        &host,
    )
    .expect("extension starts");
    let error = extension
        .call(&host, HOST_CALL_METHOD, Some(json!({})))
        .expect_err("the inner host call must be refused");
    match error {
        LinkError::Call(error) => assert_eq!(error.code, -32601),
        other => panic!("unexpected error: {other:?}"),
    }
    // 拒否は Host 側で起きるため、ハンドラには 1 件も届かない。
    assert!(host.calls().is_empty());
    extension.shutdown(&host);
}

/// Host から拡張の名前空間外を呼ぼうとすると、送信せずに拒否する。
#[test]
fn calls_outside_the_extension_namespace_are_refused_before_sending() {
    let host = TestHost::new();
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");
    let error = extension
        .call(&host, "dev.other.run", Some(json!({})))
        .expect_err("unknown namespace must not be sent");
    assert!(matches!(error, LinkError::Protocol(_)), "{error:?}");
    // 拒否後も接続は健全。
    assert!(extension.call(&host, PING_METHOD, None).is_ok());
    extension.shutdown(&host);
}

/// 常駐する子孫を持つ拡張を終了したとき、子孫も回収されること。
#[test]
fn descendants_are_reaped_when_the_extension_ends() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("grandchild.pid");
    let host = TestHost::new();
    let extension = JsonRpcExtension::spawn(
        &echo_extension_with(&["--spawn-child", &pid_file_string(&pid_file)]),
        &host,
    )
    .expect("extension starts");

    let pid = wait_for_pid(&pid_file);
    assert!(is_alive(pid), "the grandchild must be running: {pid}");
    extension.shutdown(&host);
    assert!(
        wait_until_dead(pid, Duration::from_secs(10)),
        "the grandchild must be reaped with its parent: {pid}"
    );
}

/// drop だけでも子孫を残さない（異常終了・panic 経路の安全網）。
#[test]
fn dropping_the_connection_reaps_descendants() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("grandchild.pid");
    let host = TestHost::new();
    let extension = JsonRpcExtension::spawn(
        &echo_extension_with(&["--spawn-child", &pid_file_string(&pid_file)]),
        &host,
    )
    .expect("extension starts");
    let pid = wait_for_pid(&pid_file);
    drop(extension);
    assert!(wait_until_dead(pid, Duration::from_secs(10)), "{pid}");
}

fn pid_file_string(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

fn wait_for_pid(path: &std::path::Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(path)
            && let Ok(pid) = text.trim().parse::<u32>()
        {
            return pid;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("the grandchild never reported its pid to {path:?}");
}

fn is_alive(pid: u32) -> bool {
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All);
    system.process(sysinfo::Pid::from_u32(pid)).is_some()
}

fn wait_until_dead(pid: u32, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if !is_alive(pid) {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    !is_alive(pid)
}
