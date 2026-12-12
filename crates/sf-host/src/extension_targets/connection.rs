//! v2 拡張の接続を [`TargetTransport`] として扱う adapter。
//!
//! `crates/sf-host-extension-runtime` の [`JsonRpcExtension`] は 1 本の接続を同期で操作する。
//! この adapter はそれを `TargetRouter` の要求（`sf.target.*` の転送と通知の取り出し）
//! へ写すだけで、状態は持たない。
//!
//! 接続は `Mutex` で包む。`TargetRouter` は接続を台帳から一時的に取り出してから
//! 呼ぶため、呼び出し中に同じ接続へ別経路で入ることはない。

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use serde_json::Value;
use sf_extension_api::v2::RpcNotification;
use sf_host_extension_runtime::v2::{HostMethodHandler, JsonRpcExtension};

use super::TargetTransport;

/// 1 つの v2 拡張接続をターゲットの振り分け先にする。
pub struct JsonRpcTargetTransport {
    extension: Mutex<JsonRpcExtension>,
    handler: Arc<dyn HostMethodHandler>,
}

impl JsonRpcTargetTransport {
    /// `handler` は拡張 → Host の `sf.*` に応答する。通常は [`super::TargetHostRoutes`]。
    pub fn new(extension: JsonRpcExtension, handler: Arc<dyn HostMethodHandler>) -> Self {
        Self {
            extension: Mutex::new(extension),
            handler,
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, JsonRpcExtension>, String> {
        self.extension
            .lock()
            .map_err(|_| "extension connection is unavailable".to_owned())
    }
}

impl TargetTransport for JsonRpcTargetTransport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let mut extension = self.lock()?;
        extension
            .call(self.handler.as_ref(), method, Some(params))
            .map_err(|error| error.to_string())
    }

    fn drain(&mut self, timeout: Duration) -> Result<Vec<RpcNotification>, String> {
        let mut extension = self.lock()?;
        // `pump` は 1 つのメッセージを処理する。待ち時間を過ぎたら空で返る。
        extension
            .pump(self.handler.as_ref(), timeout)
            .map_err(|error| error.to_string())?;
        Ok(extension.notifications())
    }

    fn is_closed(&mut self) -> bool {
        match self.lock() {
            Ok(mut extension) => extension.closed_reason().is_some(),
            // lock を取れない接続は使えないものとして扱う。
            Err(_) => true,
        }
    }
}
