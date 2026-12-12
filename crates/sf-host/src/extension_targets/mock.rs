//! テスト用の拡張接続。
//!
//! 実プロセスの起動は `crates/sf-host-extension-runtime` の `tests/v2.rs` が持つ。ここでは
//! 振り分けと wire の応答だけを見たいので、拡張の応答を固定する。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sf_extension_api::v2::{
    RpcNotification,
    target::{self, TargetDescriptor, TargetStatus},
};

use super::TargetTransport;

/// 拡張へ送った (method, params) の記録。
pub(crate) type CallLog = Arc<Mutex<Vec<(String, Value)>>>;

pub(crate) struct MockTarget {
    pub(crate) calls: CallLog,
    /// `sf.target.list` が返す一覧。
    pub(crate) targets: Vec<TargetDescriptor>,
    /// 次の `drain` で返す通知。
    pub(crate) notifications: Vec<RpcNotification>,
    pub(crate) closed: bool,
}

impl MockTarget {
    pub(crate) fn new(targets: &[(&str, TargetStatus)]) -> (Self, CallLog) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let targets = targets
            .iter()
            .map(|(id, status)| TargetDescriptor {
                target_id: (*id).to_owned(),
                label: (*id).to_owned(),
                kind: "sandbox".to_owned(),
                status: *status,
            })
            .collect();
        (
            Self {
                calls: Arc::clone(&calls),
                targets,
                notifications: Vec::new(),
                closed: false,
            },
            calls,
        )
    }

    /// 端末出力の通知を積む。
    pub(crate) fn push_output(&mut self, target_id: &str, terminal_id: &str, data: &str) {
        self.notifications.push(RpcNotification::new(
            target::OUTPUT_NOTIFICATION,
            Some(json!({
                "targetId": target_id,
                "type": "terminal",
                "terminalId": terminal_id,
                "data": data
            })),
        ));
    }
}

impl TargetTransport for MockTarget {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), params.clone()));
        match method {
            target::LIST_METHOD => Ok(json!({ "targets": self.targets })),
            target::CREATE_METHOD => {
                let created = TargetDescriptor {
                    target_id: "created-1".to_owned(),
                    label: "created".to_owned(),
                    kind: "sandbox".to_owned(),
                    status: TargetStatus::Ready,
                };
                self.targets.push(created.clone());
                Ok(json!({ "target": created }))
            }
            target::DESTROY_METHOD => {
                let target_id = params.get("targetId").and_then(Value::as_str);
                self.targets
                    .retain(|target| Some(target.target_id.as_str()) != target_id);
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

    fn drain(&mut self, _timeout: Duration) -> Result<Vec<RpcNotification>, String> {
        Ok(std::mem::take(&mut self.notifications))
    }

    fn is_closed(&mut self) -> bool {
        self.closed
    }
}
