//! v2 拡張（JSON-RPC over stdio）の起動と台帳接続。
//!
//! v1（Wasm / native の supervisor 経由）とは独立した経路で、`.snowfairy` package に
//! 同梱されたネイティブ実行ファイルを直接 spawn し、stdin/stdout を 1 行 1 JSON-RPC
//! で話す。配置は既存の入口（`host/extensions-entry`）を再利用し、package 内の
//! `v2.json` が v2 としての起動指定になる。
//!
//! 起動は Host 起動時に 1 度だけ行う（v1 の「反映は再起動」と同じ）。1 つの拡張の
//! 失敗はその拡張の記録に残し、Host の起動も他の拡張も止めない。

use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
};

use host_extension_runtime::v2::JsonRpcExtension;
use protocol_extension_api::v2::{CapabilityVersions, MethodCatalog, MethodEffect, MethodSpec};

use super::extension_targets::{
    JsonRpcTargetTransport, TargetHostRoutes, TargetRouter, TargetTransport,
};

/// package 内の v2 起動指定。署名対象の `files` に含めて宣言する。
pub const SIDECAR_FILE: &str = "v2.json";
/// 起動指定の schema。解釈できる版だけを読む。
pub const SIDECAR_SCHEMA: u32 = 1;
/// 起動指定の上限。package の file としては小さい想定。
pub const MAX_SIDECAR_BYTES: usize = 4096;
/// 実行 path の上限。目録の ID と同じく短い想定。
pub const MAX_EXECUTABLE_BYTES: usize = 256;
/// 起動引数の上限。
pub const MAX_SIDECAR_ARGS: usize = 16;
/// 起動引数 1 件の上限。
pub const MAX_SIDECAR_ARG_BYTES: usize = 512;

/// 検証済みの v2 起動指定は、そのまま実行時の起動指定になる。
pub type V2Launch = host_extension_runtime::v2::ExtensionLaunch;

/// 拡張 ID → 宣言した独自メソッド。`sf.ui` のアクション実行時に効果を参照する。
#[derive(Clone, Default)]
pub struct V2Methods(Arc<Mutex<BTreeMap<String, MethodCatalog>>>);

impl V2Methods {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, id: &str, methods: MethodCatalog) {
        if let Ok(mut methods_map) = self.0.lock() {
            methods_map.insert(id.to_owned(), methods);
        }
    }

    pub fn effect(&self, id: &str, method: &str) -> Option<MethodEffect> {
        self.specs(id)
            .iter()
            .flatten()
            .find(|spec| spec.name == method)
            .map(|spec| spec.effect)
    }

    /// 拡張が宣言した独自メソッドの一覧。アクションの効果判定に使う。
    pub fn specs(&self, id: &str) -> Option<Vec<MethodSpec>> {
        self.0
            .lock()
            .ok()?
            .get(id)
            .map(|catalog| catalog.iter().cloned().collect())
    }
}

/// `installed/<id>/v2.json` の読み取りと検証。署名検証は呼び出し側
/// （`loader.load_installed` の `files`）が済ませた bytes を渡す。
pub fn parse_sidecar(id: &str, bytes: &[u8]) -> Result<V2Launch, String> {
    if bytes.len() > MAX_SIDECAR_BYTES {
        return Err("v2.json is too large".to_owned());
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "v2.json is not JSON".to_owned())?;
    let schema = value
        .get("schema")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "v2.json needs schema 1".to_owned())?;
    if schema != u64::from(SIDECAR_SCHEMA) {
        return Err("unsupported v2.json schema".to_owned());
    }
    let extension = value
        .get("extension")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "v2.json needs extension".to_owned())?;
    if extension != id {
        return Err("v2.json names another extension".to_owned());
    }
    let executable = value
        .get("executable")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "v2.json needs executable".to_owned())?;
    let relative = validated_relative_path(executable)?;
    let mut args = Vec::new();
    if let Some(list) = value.get("args") {
        let list = list
            .as_array()
            .ok_or_else(|| "v2.json args must be an array".to_owned())?;
        if list.len() > MAX_SIDECAR_ARGS {
            return Err("v2.json has too many args".to_owned());
        }
        for argument in list {
            let argument = argument
                .as_str()
                .ok_or_else(|| "v2.json args must be strings".to_owned())?;
            if argument.len() > MAX_SIDECAR_ARG_BYTES || argument.contains('\0') {
                return Err("v2.json arg is invalid".to_owned());
            }
            args.push(argument.to_owned());
        }
    }
    Ok(V2Launch::new(id, relative).with_args(args))
}

/// package 内の実行 path。絶対 path・親参照・Windows の接頭辞は受けない。
fn validated_relative_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.len() > MAX_EXECUTABLE_BYTES || raw.contains('\0') {
        return Err("v2.json executable is invalid".to_owned());
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err("v2.json executable must be relative".to_owned());
    }
    let mut collected = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => collected.push(part),
            _ => return Err("v2.json executable must stay in the package".to_owned()),
        }
    }
    if collected.as_os_str().is_empty() {
        return Err("v2.json executable is invalid".to_owned());
    }
    Ok(collected)
}

/// 検証済みの起動指定から実プロセスを起動し、台帳へ接続する。
///
/// `sf.target` を宣言する拡張はターゲット台帳へ載せ、載せない拡張は
/// パネル（`sf.ui`）や独自メソッドの提供元として接続だけを残す。
/// 戻り値はターゲット台帳へ載せたか。
pub fn register_extension(
    router: &Arc<Mutex<TargetRouter>>,
    methods: &V2Methods,
    id: &str,
    capabilities: &CapabilityVersions,
    catalog: MethodCatalog,
    transport: Box<dyn TargetTransport>,
) -> Result<bool, String> {
    methods.record(id, catalog);
    let mut router = router
        .lock()
        .map_err(|_| "target router is unavailable".to_owned())?;
    if !capabilities.implements_target() {
        router.attach_connection(id, transport);
        return Ok(false);
    }
    router.attach(id, transport)?;
    Ok(true)
}

/// 起動指定を順に接続する。1 件の失敗は記録に残し、残りを続ける。
pub fn connect_all(
    router: &Arc<Mutex<TargetRouter>>,
    methods: &V2Methods,
    launches: Vec<V2Launch>,
) -> BTreeMap<String, String> {
    let mut failures = BTreeMap::new();
    for launch in launches {
        if let Err(error) = connect_one(router, methods, &launch) {
            failures.insert(launch.id.clone(), error);
        }
    }
    failures
}

fn connect_one(
    router: &Arc<Mutex<TargetRouter>>,
    methods: &V2Methods,
    launch: &V2Launch,
) -> Result<(), String> {
    let handler = TargetHostRoutes::new(Arc::clone(router));
    let extension = JsonRpcExtension::spawn(launch, &handler).map_err(|error| error.to_string())?;
    // transport へ移す前に、借りている値を複写する。
    let id = extension.id().to_owned();
    let capabilities = extension.capabilities().clone();
    let catalog = extension.methods().clone();
    register_extension(
        router,
        methods,
        &id,
        &capabilities,
        catalog,
        Box::new(JsonRpcTargetTransport::new(extension, Arc::new(handler))),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
