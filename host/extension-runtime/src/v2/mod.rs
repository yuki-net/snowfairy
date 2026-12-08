//! Extension API v2 の拡張プロセスとの接続。
//!
//! v1 の supervisor（拡張ホストプロセス経由で Wasm / native を実行する）とは
//! 独立した経路で、v2 拡張のバイナリを直接 spawn し、stdin/stdout を
//! **1 行 1 JSON-RPC 2.0** として話す。v1 の経路は変更しない。
//!
//! 接続時に [`JsonRpcExtension::spawn`] が `sf.lifecycle.init` を送り、
//! `protocolVersion` を交渉してから Capability と拡張独自メソッドの宣言を受け取る。
//! 独自メソッドが予約プレフィックス `sf.*` を名乗る宣言はここで拒否する。
//!
//! 拡張 → Host の呼び出しは `sf.*` にだけ応答する（拡張が自分のメソッドを Host 経由で
//! 呼び直す経路は作らない）。Host → 拡張は `sf.*`（標準契約の実装）と
//! `<拡張ID>.*`（独自メソッド）へ送れる。
//!
//! 呼び出しは同期的で、待っている間に届いた通知は [`JsonRpcExtension::notifications`]
//! から取り出す。UI スレッドから直接呼ばず、Host の worker 側で回す。

use std::{
    collections::VecDeque,
    path::PathBuf,
    time::{Duration, Instant},
};

use protocol_extension_api::v2::{
    CapabilityVersions, HOST_NAMESPACE_PREFIX, METHOD_NOT_FOUND, MethodCatalog, MethodEffect,
    MethodScope, PROTOCOL_VERSION, RpcError, RpcId, RpcMessage, RpcNotification, RpcRequest,
    RpcResponse,
    lifecycle::{INIT_METHOD, LifecycleInitParams, SHUTDOWN_METHOD, parse_init_result},
    openrpc,
};
use serde_json::Value;

mod child;
#[cfg(windows)]
mod job;

pub use child::TERMINATION_TIMEOUT;

use child::{ChildLine, ChildProcess};

/// 通常の呼び出しの待ち時間。v1 の supervisor と同じ上限に揃える。
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// `sf.lifecycle.init` の待ち時間。起動直後の初期化に長く待たない。
pub const INIT_TIMEOUT: Duration = Duration::from_secs(5);
/// 監視 loop の 1 回の待ち時間。
const POLL: Duration = Duration::from_millis(50);
/// 拡張から受け取る通知の保持上限。超えた分は古いものから捨てる。
pub const MAX_PENDING_NOTIFICATIONS: usize = 256;

/// Host 側の `sf.*` を実装し、拡張からの呼び出しに応答する。
pub trait HostMethodHandler: Send + Sync {
    /// `extension` は呼び出し元の拡張 ID。`sf.*` のメソッドだけが届く。
    fn call(
        &self,
        extension: &str,
        method: &str,
        params: Option<&Value>,
    ) -> Result<Value, RpcError>;

    /// 拡張が終了したときに、その拡張が保持していた Host 側の資源を解放する。
    fn released(&self, _extension: &str) {}
}

/// 拡張プロセスの起動指定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionLaunch {
    /// 起動前に確定している拡張 ID。init の応答と一致しなければ接続しない。
    pub id: String,
    pub executable: PathBuf,
    pub args: Vec<String>,
}

impl ExtensionLaunch {
    pub fn new(id: impl Into<String>, executable: impl Into<PathBuf>) -> Self {
        Self {
            id: id.into(),
            executable: executable.into(),
            args: Vec::new(),
        }
    }

    pub fn with_args(mut self, args: impl IntoIterator<Item = String>) -> Self {
        self.args = args.into_iter().collect();
        self
    }
}

/// v2 拡張との接続で起きる失敗。
#[derive(Clone, Debug, PartialEq)]
pub enum LinkError {
    /// プロセスを起動できない。
    Spawn(String),
    /// stdio の読み書きが失敗した。
    Transport(String),
    /// 拡張が終了した、または接続が閉じた。
    Closed(String),
    /// 期限内に応答が無い。
    Timeout,
    /// 契約に反する応答（版の不一致、名前空間違反、未知の id など）。
    Protocol(String),
    /// 拡張が返したエラー応答。
    Call(RpcError),
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(message) => write!(formatter, "extension cannot start: {message}"),
            Self::Transport(message) => write!(formatter, "extension transport failed: {message}"),
            Self::Closed(message) => write!(formatter, "extension closed: {message}"),
            Self::Timeout => formatter.write_str("extension did not answer in time"),
            Self::Protocol(message) => write!(formatter, "extension broke the contract: {message}"),
            Self::Call(error) => {
                write!(formatter, "extension returned an error: {}", error.message)
            }
        }
    }
}

impl std::error::Error for LinkError {}

/// 1 つの v2 拡張プロセスへの接続。
pub struct JsonRpcExtension {
    id: String,
    capabilities: CapabilityVersions,
    methods: MethodCatalog,
    process: ChildProcess,
    next_id: i64,
    notifications: VecDeque<RpcNotification>,
    /// 読み取り側が終了を観測した理由。終了状態の取得は OS の後始末に依存するため、
    /// EOF を観測した時点で確定させる。
    closed: Option<String>,
}

impl JsonRpcExtension {
    /// 拡張を起動し、`sf.lifecycle.init` を交渉して接続を確立する。
    ///
    /// 交渉に失敗した場合、起動したプロセスは [`LinkError`] を返す前に回収する。
    pub fn spawn(
        launch: &ExtensionLaunch,
        handler: &dyn HostMethodHandler,
    ) -> Result<Self, LinkError> {
        let process = ChildProcess::spawn(&launch.executable, &launch.args)?;
        let mut extension = Self {
            id: launch.id.clone(),
            capabilities: CapabilityVersions::new(),
            methods: MethodCatalog::new(),
            process,
            next_id: 1,
            notifications: VecDeque::new(),
            closed: None,
        };
        let params = LifecycleInitParams::new(PROTOCOL_VERSION);
        let value = serde_json::to_value(&params)
            .map_err(|error| LinkError::Protocol(error.to_string()))?;
        let result = extension.request(handler, INIT_METHOD, Some(value), INIT_TIMEOUT)?;
        let init =
            parse_init_result(&result).map_err(|error| LinkError::Protocol(error.to_string()))?;
        if init.extension_id != extension.id {
            return Err(LinkError::Protocol(format!(
                "extension reported id '{}' but '{}' was started",
                init.extension_id, extension.id
            )));
        }
        let scope = MethodScope::extension(&init.extension_id)
            .map_err(|error| LinkError::Protocol(error.to_string()))?;
        let mut methods = MethodCatalog::new();
        for spec in init.methods {
            methods.insert(&scope, spec).map_err(|error| {
                LinkError::Protocol(format!("declared method is invalid: {error}"))
            })?;
        }
        extension.capabilities = init.capabilities;
        extension.methods = methods;
        Ok(extension)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn capabilities(&self) -> &CapabilityVersions {
        &self.capabilities
    }

    /// 拡張が宣言した独自メソッド。
    pub fn methods(&self) -> &MethodCatalog {
        &self.methods
    }

    /// 拡張が宣言した独自メソッドの OpenRPC 文書。Client はこれを UI の材料にする。
    pub fn openrpc(&self) -> Value {
        openrpc::extension_document(&self.id, &self.methods)
    }

    /// メソッドの副作用。宣言していないメソッドは `None`。
    pub fn effect(&self, method: &str) -> Option<MethodEffect> {
        self.methods.effect(method)
    }

    /// Host → 拡張の呼び出し。待っている間に拡張から届いた呼び出しにも応答する。
    pub fn call(
        &mut self,
        handler: &dyn HostMethodHandler,
        method: &str,
        params: Option<Value>,
    ) -> Result<Value, LinkError> {
        self.request(handler, method, params, CALL_TIMEOUT)
    }

    /// 応答を待たない Host → 拡張の通知。
    pub fn notify(&mut self, method: &str, params: Option<Value>) -> Result<(), LinkError> {
        self.write(RpcMessage::Notification(RpcNotification::new(
            method, params,
        )))
    }

    /// 保留している通知を新しい順序のまま取り出す。
    pub fn notifications(&mut self) -> Vec<RpcNotification> {
        self.notifications.drain(..).collect()
    }

    /// 拡張からの呼び出しと通知を 1 つ処理する。呼び出しが無いまま `timeout` を
    /// 過ぎたら `Ok(())` を返す。Host の待ち受け loop から呼ぶ。
    pub fn pump(
        &mut self,
        handler: &dyn HostMethodHandler,
        timeout: Duration,
    ) -> Result<(), LinkError> {
        self.poll(handler, timeout).map(|_| ())
    }

    /// 接続が閉じた理由。まだ動いていれば `Option::None`。
    pub fn closed_reason(&mut self) -> Option<String> {
        if self.closed.is_none() {
            // 読み取り側がまだ EOF を観測していない場合に備え、終了状態も見る。
            self.closed = self.process.exited().map(|status| format!("{status}"));
        }
        self.closed.clone()
    }

    /// 拡張を終了し、子孫を回収する。接続は再利用できない。
    pub fn shutdown(mut self, handler: &dyn HostMethodHandler) {
        let _ = self.request(
            handler,
            SHUTDOWN_METHOD,
            Some(serde_json::json!({})),
            POLL * 4,
        );
        self.process.terminate();
        handler.released(&self.id);
    }

    fn request(
        &mut self,
        handler: &dyn HostMethodHandler,
        method: &str,
        params: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, LinkError> {
        let scope = MethodScope::extension(&self.id)
            .map_err(|error| LinkError::Protocol(error.to_string()))?;
        scope
            .accepts_host_call(method)
            .map_err(|error| LinkError::Protocol(error.to_string()))?;
        let id = RpcId::Number(self.next_id);
        self.next_id += 1;
        self.write(RpcMessage::request(RpcRequest::new(
            id.clone(),
            method,
            params,
        )))?;
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(LinkError::Timeout);
            }
            let Some(response) = self.poll(handler, remaining.min(POLL))? else {
                continue;
            };
            if response.id != id {
                return Err(LinkError::Protocol(format!(
                    "response id {:?} does not match the outstanding request",
                    response.id
                )));
            }
            return match (response.result, response.error) {
                (Some(result), None) => Ok(result),
                (None, Some(error)) => Err(LinkError::Call(error)),
                _ => Err(LinkError::Protocol(
                    "response must carry exactly one of result or error".into(),
                )),
            };
        }
    }

    /// 拡張から届く次のメッセージを処理する。応答ならそれを返し、呼び出しや通知は
    /// ここで片付けて `None` を返す。
    fn poll(
        &mut self,
        handler: &dyn HostMethodHandler,
        timeout: Duration,
    ) -> Result<Option<RpcResponse>, LinkError> {
        match self.process.recv(timeout) {
            ChildLine::Timeout => Ok(None),
            ChildLine::Closed(message) => {
                self.closed = Some(message.clone());
                Err(LinkError::Closed(match self.process.exited() {
                    Some(status) => format!("{message} ({status})"),
                    None => message,
                }))
            }
            ChildLine::Message(line) => self.handle_line(handler, &line),
        }
    }

    fn handle_line(
        &mut self,
        handler: &dyn HostMethodHandler,
        line: &[u8],
    ) -> Result<Option<RpcResponse>, LinkError> {
        let message =
            RpcMessage::parse_line(line).map_err(|error| LinkError::Protocol(error.message))?;
        match message {
            RpcMessage::Response(response) => Ok(Some(response)),
            RpcMessage::Notification(notification) => {
                if self.notifications.len() >= MAX_PENDING_NOTIFICATIONS {
                    self.notifications.pop_front();
                }
                self.notifications.push_back(notification);
                Ok(None)
            }
            RpcMessage::Request(request) => {
                let reply = self.serve(handler, request);
                self.write(RpcMessage::Response(reply))?;
                Ok(None)
            }
        }
    }

    /// 拡張 → Host の呼び出し。`sf.*` 以外は受け付けない。
    fn serve(&self, handler: &dyn HostMethodHandler, request: RpcRequest) -> RpcResponse {
        if !request.method.starts_with(HOST_NAMESPACE_PREFIX) {
            return RpcResponse::err(
                request.id,
                RpcError::with_data(
                    METHOD_NOT_FOUND,
                    "an extension may only call host-defined 'sf.' methods",
                    serde_json::json!({ "method": request.method }),
                ),
            );
        }
        match handler.call(&self.id, &request.method, request.params.as_ref()) {
            Ok(result) => RpcResponse::ok(request.id, result),
            Err(error) => RpcResponse::err(request.id, error),
        }
    }

    fn write(&self, message: RpcMessage) -> Result<(), LinkError> {
        let bytes = message
            .encode_line()
            .map_err(|error| LinkError::Protocol(error.message))?;
        self.process.write_line(bytes)
    }
}

impl std::fmt::Debug for JsonRpcExtension {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("JsonRpcExtension")
            .field("id", &self.id)
            .field("capabilities", &self.capabilities)
            .field("methods", &self.methods.len())
            .finish_non_exhaustive()
    }
}

impl Drop for JsonRpcExtension {
    fn drop(&mut self) {
        // shutdown を呼ばずに落ちた場合も、子孫を残さずに回収する。
        self.process.terminate();
    }
}
