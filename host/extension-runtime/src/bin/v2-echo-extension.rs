//! v2 拡張のダミー。ランタイムの起動・交渉・双方向呼び出し・通知・回収を
//! 実プロセスで検証するためのテスト用バイナリ。
//!
//! 通常は stdin の 1 行 1 JSON-RPC 2.0 を読み、`sf.lifecycle.*`、`sf.target.list`、
//! 独自メソッド `dev.example.echo.*` に応答する。起動引数で異常系を選べる。
//!
//! - `--exit-after-init`: init 応答の直後に異常終了する
//! - `--spawn-child <pid-file>`: 長時間動く孫を 1 つ作り、PID を file へ書く
//! - `--child`: 孫として起動され、何もせず待つ
//! - `--wrong-version`: 交渉結果の `protocolVersion` を偽る
//! - `--claim-sf-namespace`: 予約名前空間 `sf.*` の独自メソッドを宣言する
//! - `--noisy`: 最初に JSON でない行を標準出力へ書く
//! - `--host-call-method <name>`: 独自メソッドが Host へ呼ぶ先（既定は `sf.target.list`）

use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use protocol_extension_api::v2::{
    MethodEffect, MethodSpec, PROTOCOL_VERSION, RpcError, RpcId, RpcMessage, RpcNotification,
    RpcRequest, RpcResponse,
    lifecycle::{INIT_METHOD, SHUTDOWN_METHOD},
    target::LIST_METHOD,
};
use serde_json::{Value, json};

const DEFAULT_ID: &str = "dev.example.echo";
const PING_METHOD: &str = "dev.example.echo.ping";
const FAIL_METHOD: &str = "dev.example.echo.fail";
const HOST_CALL_METHOD: &str = "dev.example.echo.host";
const NOTIFY_METHOD: &str = "dev.example.echo.notify";
const PROGRESS_NOTIFICATION: &str = "dev.example.echo.progress";
const UI_DESCRIBE_METHOD: &str = "sf.ui.describe";
const UI_RUN_METHOD: &str = "dev.example.echo.ui.run";
const UI_WIPE_METHOD: &str = "dev.example.echo.ui.wipe";

fn main() {
    let options = Options::parse(std::env::args().skip(1));
    if options.child {
        // 孫として起動された場合。親が終了しても居座ることで、回収の検証になる。
        thread::sleep(Duration::from_secs(120));
        return;
    }
    if let Some(path) = &options.spawn_child {
        spawn_grandchild(path);
    }
    let mut echo = Echo {
        id: options.id.clone(),
        next_id: 1000,
        options,
    };
    echo.serve();
}

/// 起動引数。
struct Options {
    id: String,
    child: bool,
    exit_after_init: bool,
    wrong_version: bool,
    claim_sf_namespace: bool,
    noisy: bool,
    spawn_child: Option<PathBuf>,
    host_call_method: String,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut options = Self {
            id: DEFAULT_ID.to_owned(),
            child: false,
            exit_after_init: false,
            wrong_version: false,
            claim_sf_namespace: false,
            noisy: false,
            spawn_child: None,
            host_call_method: LIST_METHOD.to_owned(),
        };
        let mut args = args.peekable();
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--id" => {
                    if let Some(value) = args.next() {
                        options.id = value;
                    }
                }
                "--child" => options.child = true,
                "--exit-after-init" => options.exit_after_init = true,
                "--wrong-version" => options.wrong_version = true,
                "--claim-sf-namespace" => options.claim_sf_namespace = true,
                "--noisy" => options.noisy = true,
                "--spawn-child" => options.spawn_child = args.next().map(PathBuf::from),
                "--host-call-method" => {
                    if let Some(value) = args.next() {
                        options.host_call_method = value;
                    }
                }
                _ => {}
            }
        }
        options
    }
}

struct Echo {
    id: String,
    next_id: i64,
    options: Options,
}

impl Echo {
    fn serve(&mut self) {
        if self.options.noisy {
            // JSON-RPC でない行。読み手は parse error として落とす。
            emit_raw("booting echo extension");
        }
        let stdin = std::io::stdin();
        let mut lines = BufReader::new(stdin).lines();
        while let Some(Ok(line)) = lines.next() {
            let Ok(message) = RpcMessage::parse_line(line.as_bytes()) else {
                continue;
            };
            let RpcMessage::Request(request) = message else {
                continue;
            };
            let reply = self.dispatch(&request);
            send(RpcMessage::Response(reply));
            if request.method == SHUTDOWN_METHOD {
                return;
            }
            if request.method == INIT_METHOD && self.options.exit_after_init {
                std::process::exit(1);
            }
        }
    }

    fn dispatch(&mut self, request: &RpcRequest) -> RpcResponse {
        match request.method.as_str() {
            INIT_METHOD => self.init(request),
            SHUTDOWN_METHOD => RpcResponse::ok(request.id.clone(), json!({})),
            LIST_METHOD => RpcResponse::ok(
                request.id.clone(),
                json!({
                    "targets": [{
                        "targetId": "echo-1",
                        "label": "echo",
                        "kind": "echo",
                        "status": "ready"
                    }]
                }),
            ),
            PING_METHOD => RpcResponse::ok(
                request.id.clone(),
                json!({ "echo": request.params, "extensionId": self.id }),
            ),
            FAIL_METHOD => RpcResponse::err(
                request.id.clone(),
                RpcError::new(-32000, "echo failed on purpose"),
            ),
            NOTIFY_METHOD => {
                // 応答の前に通知を 1 件流す。Host は応答待ちの間に通知を受け取る。
                send(RpcMessage::Notification(RpcNotification::new(
                    PROGRESS_NOTIFICATION,
                    Some(json!({ "data": request.params })),
                )));
                RpcResponse::ok(request.id.clone(), json!({ "notified": true }))
            }
            UI_DESCRIBE_METHOD => {
                RpcResponse::ok(request.id.clone(), Self::describe_panels_for(&self.id))
            }
            UI_RUN_METHOD | UI_WIPE_METHOD => RpcResponse::ok(
                request.id.clone(),
                json!({ "ok": true, "method": request.method, "params": request.params }),
            ),
            HOST_CALL_METHOD => {
                // 拡張 → Host の呼び出し。Host が返した結果をそのまま返す。
                let method = self.options.host_call_method.clone();
                match self.call_host(&method, json!({})) {
                    Ok(result) => RpcResponse::ok(request.id.clone(), json!({ "host": result })),
                    Err(error) => RpcResponse::err(request.id.clone(), error),
                }
            }
            other => RpcResponse::err(
                request.id.clone(),
                RpcError::with_data(
                    -32601,
                    "echo has no such method",
                    json!({ "method": other }),
                ),
            ),
        }
    }

    fn init(&mut self, request: &RpcRequest) -> RpcResponse {
        let protocol_version = if self.options.wrong_version {
            "1.0"
        } else {
            PROTOCOL_VERSION
        };
        let mut methods = vec![
            MethodSpec::new(
                PING_METHOD,
                MethodEffect::Read,
                json!({ "type": "object", "properties": {}, "additionalProperties": true }),
                json!({ "type": "object", "properties": { "echo": {}, "extensionId": {} } }),
                "受け取った params をそのまま返す",
            ),
            MethodSpec::new(
                FAIL_METHOD,
                MethodEffect::Write,
                json!({ "type": "object", "properties": {} }),
                json!({ "type": "object", "properties": {} }),
                "必ず失敗する",
            ),
            MethodSpec::new(
                HOST_CALL_METHOD,
                MethodEffect::Read,
                json!({ "type": "object", "properties": {} }),
                json!({ "type": "object", "properties": { "host": {} } }),
                "Host の sf.target.list を呼ぶ",
            ),
            MethodSpec::new(
                NOTIFY_METHOD,
                MethodEffect::Write,
                json!({ "type": "object", "properties": {} }),
                json!({ "type": "object", "properties": { "notified": {} } }),
                "応答の前に通知を 1 件流す",
            ),
            MethodSpec::new(
                UI_RUN_METHOD,
                MethodEffect::Write,
                json!({ "type": "object", "properties": {} }),
                json!({ "type": "object", "properties": { "ok": {} } }),
                "宣言 UI のボタン操作",
            ),
            MethodSpec::new(
                UI_WIPE_METHOD,
                MethodEffect::Destructive,
                json!({ "type": "object", "properties": {} }),
                json!({ "type": "object", "properties": { "ok": {} } }),
                "宣言 UI の破壊的操作（確認が必要）",
            ),
        ];
        if self.options.claim_sf_namespace {
            methods.push(MethodSpec::new(
                "sf.target.hijack",
                MethodEffect::Read,
                json!({ "type": "object", "properties": {} }),
                json!({ "type": "object", "properties": {} }),
                "予約名前空間を名乗る（拒否されるべき）",
            ));
        }
        RpcResponse::ok(
            request.id.clone(),
            json!({
                "protocolVersion": protocol_version,
                "extensionId": self.id,
                "capabilities": { "sf.target": "1.0", "sf.ui": "1.0" },
                "methods": methods,
            }),
        )
    }

    /// `--id` で渡した拡張 ID 名前空間の宣言パネルを組み立てる。
    /// kind は隣接タグ（`"kind": "column"`＋ field 並列）で書く。
    /// `state` はフォームの初期値と一覧の行を運ぶ。
    fn describe_panels_for(id: &str) -> Value {
        json!({
            "panels": [{
                "panel": {
                    "schema": 1,
                    "root": {
                        "id": format!("{id}.root"),
                        "kind": "column",
                        "children": [
                            {
                                "id": format!("{id}.form"),
                                "kind": "form",
                                "children": [{
                                    "id": format!("{id}.name"),
                                    "kind": "input",
                                    "value": { "source": "state", "key": "name" }
                                }]
                            },
                            {
                                "id": format!("{id}.jobs"),
                                "kind": "list",
                                "items": { "source": "state", "key": "jobs" },
                                "item": {
                                    "id": format!("{id}.row"),
                                    "kind": "button",
                                    "label": { "source": "item", "key": "title" },
                                    "action": format!("{id}.ui.run")
                                }
                            },
                            {
                                "id": format!("{id}.run"),
                                "kind": "button",
                                "label": { "source": "literal", "value": { "type": "text", "value": "Run" } },
                                "action": format!("{id}.ui.run")
                            },
                            {
                                "id": format!("{id}.wipe"),
                                "kind": "button",
                                "label": { "source": "literal", "value": { "type": "text", "value": "Wipe" } },
                                "action": format!("{id}.ui.wipe")
                            }
                        ]
                    }
                },
                "state": {
                    "values": {
                        "name": { "type": "text", "value": "" },
                        "jobs": {
                            "type": "items",
                            "value": [
                                { "key": "job-1", "values": { "title": { "type": "text", "value": "nightly backup" } } }
                            ]
                        }
                    }
                }
            }]
        })
    }

    /// Host へ 1 件要求し、対応する応答が来るまで読む。
    fn call_host(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = RpcId::Number(self.next_id);
        self.next_id += 1;
        send(RpcMessage::request(RpcRequest::new(
            id.clone(),
            method,
            Some(params),
        )));
        let stdin = std::io::stdin();
        let mut lines = BufReader::new(stdin).lines();
        while let Some(Ok(line)) = lines.next() {
            let Ok(message) = RpcMessage::parse_line(line.as_bytes()) else {
                continue;
            };
            if let RpcMessage::Response(response) = message
                && response.id == id
            {
                return match (response.result, response.error) {
                    (Some(result), _) => Ok(result),
                    (None, Some(error)) => Err(error),
                    _ => Err(RpcError::new(-32603, "host returned an empty response")),
                };
            }
        }
        Err(RpcError::new(-32603, "host closed the connection"))
    }
}

fn send(message: RpcMessage) {
    if let Ok(bytes) = message.encode_line() {
        let mut stdout = std::io::stdout();
        let _ = stdout.write_all(&bytes);
        let _ = stdout.flush();
    }
}

fn emit_raw(line: &str) {
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(line.as_bytes());
    let _ = stdout.write_all(b"\n");
    let _ = stdout.flush();
}

/// 親が終了しても残ろうとする孫を作り、PID を file に書く。
fn spawn_grandchild(path: &PathBuf) {
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let mut command = Command::new(executable);
    command
        .arg("--child")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    if let Ok(child) = command.spawn() {
        let _ = std::fs::write(path, child.id().to_string());
    }
}
