//! Terminal の振り分けの単体テスト。
//!
//! 拡張は [`MockTarget`]、ローカル PTY は [`RecordingLocal`] で差し替え、
//! 「どの実行先に、どの params で送ったか」と読み取り位置の扱いだけを見る。

use std::sync::{Arc, Mutex};

use serde_json::json;
use sf_extension_api::v2::{RpcNotification, target, target::TargetStatus};
use sf_terminal::adapter::{TerminalHost, process_info, sessions};

use super::*;
use sf_host_extension_runtime::extension_targets::TargetRouter;
use sf_host_extension_runtime::extension_targets::mock::{CallLog, MockTarget};

/// ローカル PTY の代わりに、呼ばれた操作だけを記録する。
#[derive(Default)]
struct RecordingLocal {
    calls: Arc<Mutex<Vec<String>>>,
}

impl TerminalHost for RecordingLocal {
    fn information(&self) -> Result<process_info::Information, String> {
        Ok(process_info::Information {
            pty: process_info::PtyKind::Posix,
            default_shell: process_info::Command {
                program: "sh".to_owned(),
                arguments: Vec::new(),
            },
        })
    }

    fn spawn(&self, _request: &sessions::SpawnRequest) -> Result<String, String> {
        self.calls.lock().unwrap().push("spawn".to_owned());
        Ok("local-1".to_owned())
    }

    fn attach(&self, _id: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push("attach".to_owned());
        Ok(())
    }

    fn detach(&self, _id: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push("detach".to_owned());
        Ok(())
    }

    fn write(&self, _id: &str, _bytes: &[u8]) -> Result<(), String> {
        self.calls.lock().unwrap().push("write".to_owned());
        Ok(())
    }

    fn resize(&self, _id: &str, _size: sessions::Size) -> Result<(), String> {
        self.calls.lock().unwrap().push("resize".to_owned());
        Ok(())
    }

    fn read(
        &self,
        _id: &str,
        offset: u64,
        _max_bytes: u32,
        _timeout_ms: u32,
    ) -> Result<sessions::Output, String> {
        self.calls.lock().unwrap().push("read".to_owned());
        Ok(sessions::Output {
            bytes: b"local".to_vec(),
            next: offset + 5,
            lost_before: None,
            exit: None,
            read_error: None,
            write_error: None,
        })
    }

    fn kill(&self, _id: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push("kill".to_owned());
        Ok(())
    }

    fn forget(&self, _id: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push("forget".to_owned());
        Ok(())
    }
}

fn spawn_request(workspace: &str) -> sessions::SpawnRequest {
    sessions::SpawnRequest {
        workspace: workspace.to_owned(),
        program: "sh".to_owned(),
        arguments: Vec::new(),
        environment: Vec::new(),
        working_directory: "/workspace".to_owned(),
        initial_size: sessions::Size {
            columns: 80,
            rows: 24,
        },
    }
}

/// `sandbox-1` を提供する拡張を接続した台帳。
fn router_with_sandbox(target: MockTarget) -> Arc<Mutex<TargetRouter>> {
    let mut router = TargetRouter::new();
    router
        .attach("dev.example.sandbox", Box::new(target))
        .expect("targets are listed");
    Arc::new(Mutex::new(router))
}

fn ready_target() -> (MockTarget, CallLog) {
    MockTarget::new(&[("sandbox-1", TargetStatus::Ready)])
}

/// 拡張へ送った method の並び。
fn called(log: &CallLog) -> Vec<String> {
    log.lock()
        .unwrap()
        .iter()
        .map(|(method, _)| method.clone())
        .collect()
}

/// 拡張ターゲットを選択済みの host と、その記録先。
fn host_with_selected_target() -> (TargetTerminalHost, CallLog, Arc<Mutex<Vec<String>>>) {
    let (target, calls) = ready_target();
    let targets = router_with_sandbox(target);
    targets
        .lock()
        .unwrap()
        .select("workspace-1", "sandbox-1")
        .unwrap();
    let local = RecordingLocal::default();
    let local_calls = Arc::clone(&local.calls);
    let host = TargetTerminalHost::new(local, targets);
    (host, calls, local_calls)
}

#[test]
fn a_local_workspace_keeps_using_the_local_pty() {
    let (target, calls) = ready_target();
    let local = RecordingLocal::default();
    let local_calls = Arc::clone(&local.calls);
    let host = TargetTerminalHost::new(local, router_with_sandbox(target));

    let id = host.spawn(&spawn_request("workspace-1")).unwrap();
    assert_eq!(id, "local-1");
    assert_eq!(host.read(&id, 0, 1024, 10).unwrap().bytes, b"local");
    host.write(&id, b"ls\r").unwrap();
    host.resize(
        &id,
        sessions::Size {
            columns: 100,
            rows: 40,
        },
    )
    .unwrap();
    host.kill(&id).unwrap();
    host.forget(&id).unwrap();
    assert_eq!(
        *local_calls.lock().unwrap(),
        vec!["spawn", "read", "write", "resize", "kill", "forget"]
    );
    // ローカル実行では拡張へ 1 件も送らない。
    assert_eq!(called(&calls), vec![target::LIST_METHOD]);
}

#[test]
fn a_selected_target_opens_a_terminal_on_the_extension() {
    let (host, calls, local_calls) = host_with_selected_target();
    let id = host.spawn(&spawn_request("workspace-1")).unwrap();
    assert_eq!(id, "target:sandbox-1:term-1");

    let log = calls.lock().unwrap().clone();
    let (method, params) = log
        .iter()
        .find(|(method, _)| method == target::TERM_OPEN_METHOD)
        .expect("term.open must be sent");
    assert_eq!(params["targetId"], json!("sandbox-1"));
    assert_eq!(params["columns"], json!(80));
    assert_eq!(params["rows"], json!(24));
    assert_eq!(
        params.get("cwd"),
        None,
        "拡張のターゲットには Host の絶対 path を渡さない"
    );
    assert_eq!(method, target::TERM_OPEN_METHOD);
    // ローカルの PTY は開かない。
    assert!(local_calls.lock().unwrap().is_empty());

    host.write(&id, b"ls\r").unwrap();
    host.resize(
        &id,
        sessions::Size {
            columns: 120,
            rows: 40,
        },
    )
    .unwrap();
    host.kill(&id).unwrap();
    let log = calls.lock().unwrap().clone();
    let input = log
        .iter()
        .find(|(method, _)| method == target::TERM_INPUT_METHOD)
        .unwrap();
    assert_eq!(input.1["terminalId"], json!("term-1"));
    assert_eq!(input.1["data"], json!("ls\r"));
    let resize = log
        .iter()
        .find(|(method, _)| method == target::TERM_RESIZE_METHOD)
        .unwrap();
    assert_eq!(resize.1["columns"], json!(120));
    let close = log
        .iter()
        .find(|(method, _)| method == target::TERM_CLOSE_METHOD)
        .unwrap();
    assert_eq!(close.1["terminalId"], json!("term-1"));
    assert!(local_calls.lock().unwrap().is_empty());
}

#[test]
fn output_notifications_fill_the_read_buffer_with_offsets() {
    let (mut target, calls) = ready_target();
    target.push_output("sandbox-1", "term-1", "he");
    let targets = router_with_sandbox(target);
    targets
        .lock()
        .unwrap()
        .select("workspace-1", "sandbox-1")
        .unwrap();
    let host = TargetTerminalHost::new(RecordingLocal::default(), targets);
    let id = host.spawn(&spawn_request("workspace-1")).unwrap();

    let first = host.read(&id, 0, 1024, 10).unwrap();
    assert_eq!(first.bytes, b"he");
    assert_eq!(first.next, 2);
    assert_eq!(first.lost_before, None);

    // 続きは届いていないので、読み取り位置は進めない。
    let idle = host.read(&id, first.next, 1024, 10).unwrap();
    assert!(idle.bytes.is_empty());
    assert_eq!(idle.next, 2);
    assert!(calls.lock().unwrap().len() >= 2);
}

#[test]
fn notifications_for_other_terminals_or_targets_are_ignored() {
    let (mut target, _) = ready_target();
    // 別 target / 別 terminal / exec の出力は混ぜない。
    target.push_output("other", "term-1", "xx");
    target.notifications.push(RpcNotification::new(
        target::OUTPUT_NOTIFICATION,
        Some(json!({
            "targetId": "sandbox-1",
            "type": "terminal",
            "terminalId": "term-2",
            "data": "yy"
        })),
    ));
    target.notifications.push(RpcNotification::new(
        target::OUTPUT_NOTIFICATION,
        Some(json!({
            "targetId": "sandbox-1",
            "type": "exec",
            "execId": "exec-1",
            "data": "zz"
        })),
    ));
    let targets = router_with_sandbox(target);
    targets
        .lock()
        .unwrap()
        .select("workspace-1", "sandbox-1")
        .unwrap();
    let host = TargetTerminalHost::new(RecordingLocal::default(), targets);
    let id = host.spawn(&spawn_request("workspace-1")).unwrap();

    let output = host.read(&id, 0, 1024, 10).unwrap();
    assert!(output.bytes.is_empty(), "他の Terminal の出力は入れない");
    assert_eq!(output.next, 0);
}

#[test]
fn the_exit_notification_ends_the_terminal() {
    let (mut target, _) = ready_target();
    target.notifications.push(RpcNotification::new(
        target::EXITED_NOTIFICATION,
        Some(json!({
            "targetId": "sandbox-1",
            "type": "terminal",
            "terminalId": "term-1",
            "code": 3
        })),
    ));
    let targets = router_with_sandbox(target);
    targets
        .lock()
        .unwrap()
        .select("workspace-1", "sandbox-1")
        .unwrap();
    let host = TargetTerminalHost::new(RecordingLocal::default(), targets);
    let id = host.spawn(&spawn_request("workspace-1")).unwrap();

    let output = host.read(&id, 0, 1024, 10).unwrap();
    assert_eq!(output.exit.map(|exit| exit.code), Some(Some(3)));
}

/// 保持しきれない出力は落とし、読み取り位置が飛んだことを伝える。
#[test]
fn overflowing_output_reports_lost_bytes_and_resumes_from_the_buffer_start() {
    let mut buffer = OutputBuffer::with_limit(4);
    buffer.push(b"abcdef");
    // 先頭 2 byte は落ちている。読み手は「2 から読み直す」合図を受け取る。
    let (bytes, next, lost) = buffer.read(0, 16);
    assert_eq!(bytes, b"cdef");
    assert_eq!(next, 6);
    assert_eq!(lost, Some(2), "落とした先頭を伝える");

    // 飛んだことを伝えた後は、その位置から普通に読める。
    buffer.push(b"gh");
    let (bytes, next, lost) = buffer.read(6, 16);
    assert_eq!(bytes, b"gh");
    assert_eq!(next, 8);
    assert_eq!(lost, None);

    // 保持範囲（4 以降）より前を読もうとしたら、また落ちた先頭を伝える。
    let (bytes, next, lost) = buffer.read(3, 16);
    assert_eq!(bytes, b"efgh");
    assert_eq!(next, 8);
    assert_eq!(lost, Some(4));
}
