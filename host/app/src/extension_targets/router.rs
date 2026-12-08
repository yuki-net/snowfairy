//! 選択中のターゲットへの振り分けと、拡張間呼び出しの Host 中継。

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use protocol_extension_api::v2::{
    RpcNotification,
    target::{
        self, TargetDescriptor, TargetExecCancelParams, TargetExecStartParams,
        TargetExecStartResult, TargetFsReadParams, TargetFsReadResult, TargetFsWriteParams,
        TargetGitDiffParams, TargetGitDiffResult, TargetGitStatusParams, TargetGitStatusResult,
        TargetListResult, TargetParams, TargetPort, TargetPortsResult, TargetStatus,
        TargetStatusResult, TargetTermCloseParams, TargetTermInputParams, TargetTermOpenParams,
        TargetTermOpenResult, TargetTermResizeParams,
    },
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{LOCAL_TARGET_ID, TargetEntry, TargetRegistry, TargetSelection, local_target_entry};

/// 実行の振り分け先。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetRoute {
    /// Host 自身が実行する。
    Local,
    /// 拡張が実行する。値は提供元の拡張 ID。
    Extension(String),
}

/// Host から v2 拡張のターゲットへ要求を送る経路。
///
/// 実プロセスの接続（`host_extension_runtime::v2::JsonRpcExtension`）とテスト用の
/// 差し替えを同じ形で扱う。拡張の起動そのものはランタイム側の責務で、ここは
/// 「呼べる相手か」だけを扱う。
pub trait TargetTransport: Send {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// 拡張から届く通知を受け取る。待ち時間の上限は `timeout`。
    ///
    /// Host → 拡張の呼び出しを待っている間に届いた通知も、接続側の実装が退避して
    /// ここで返す。返した通知は Host が消費する（同じ通知を二度返さない）。
    fn drain(&mut self, timeout: Duration) -> Result<Vec<RpcNotification>, String>;
    /// 接続が閉じたか。閉じた接続のターゲットは台帳から落とす。
    fn is_closed(&mut self) -> bool;
}

/// 拡張が提供するターゲットの台帳と、Workspace ごとの選択。
pub struct TargetRouter {
    registry: TargetRegistry,
    selection: TargetSelection,
    transports: BTreeMap<String, Box<dyn TargetTransport>>,
}

impl Default for TargetRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl TargetRouter {
    pub fn new() -> Self {
        Self {
            registry: TargetRegistry::new(),
            selection: TargetSelection::new(),
            transports: BTreeMap::new(),
        }
    }

    /// 拡張を接続し、提供するターゲットを台帳へ載せる。
    ///
    /// 一覧の取得に失敗した拡張は接続として残さない（呼べない相手を台帳に置かない）。
    /// `sf.target` を宣言しない拡張は [`Self::attach_connection`] で接続だけを
    /// 保持する（パネル提供元として残す）。
    pub fn attach(
        &mut self,
        extension: impl Into<String>,
        mut transport: Box<dyn TargetTransport>,
    ) -> Result<Vec<TargetDescriptor>, String> {
        let extension = extension.into();
        let targets = list_targets(transport.as_mut())?;
        self.registry.set(extension.clone(), targets.clone());
        self.transports.insert(extension, transport);
        Ok(targets)
    }

    /// 台帳を拡張の現在値へ合わせる。停止・作成の反映に使う。
    pub fn refresh(&mut self, extension: &str) -> Result<(), String> {
        let targets = self.with_transport(extension, |transport| list_targets(transport))??;
        self.registry.set(extension, targets);
        Ok(())
    }

    /// 拡張から届く通知を集める。待ち時間は `timeout`。
    pub fn drain_notifications(
        &mut self,
        target_id: &str,
        timeout: Duration,
    ) -> Result<Vec<RpcNotification>, String> {
        let extension = self
            .registry
            .provider_of(target_id)
            .ok_or_else(|| format!("target {target_id} is not provided by an extension"))?
            .to_owned();
        self.with_transport(&extension, |transport| transport.drain(timeout))?
    }

    /// 接続を台帳から一時的に取り出して使う。
    ///
    /// 取り出している間に同じ拡張へ送ろうとした呼び出しは「接続されていない」として
    /// 失敗する（無限の往復を作らない）。呼び出し中は `TargetRouter` の lock
    /// （`Arc<Mutex<_>>` の guard）を保持したままにしないこと。拡張からの
    /// `sf.target.*` が同スレッドで戻ると [`TargetHostRoutes`] が同じ lock を
    /// 取り直して止まる。現状の呼び出し側は guard を保持したまま呼ぶため、
    /// 拡張起点の並行呼び出しとは組み合わせない（逐次の要求・応答だけを扱う）。
    fn with_transport<T>(
        &mut self,
        extension: &str,
        use_it: impl FnOnce(&mut dyn TargetTransport) -> T,
    ) -> Result<T, String> {
        let mut transport = self
            .transports
            .remove(extension)
            .ok_or_else(|| format!("extension {extension} is not connected"))?;
        let outcome = use_it(transport.as_mut());
        self.transports.insert(extension.to_owned(), transport);
        Ok(outcome)
    }

    /// 接続だけを保持する。`sf.target` を宣言しない拡張（パネルの提供元など）は
    /// 台帳へ載せず、呼び出しと通知の相手として残す。
    pub fn attach_connection(
        &mut self,
        extension: impl Into<String>,
        transport: Box<dyn TargetTransport>,
    ) {
        self.transports.insert(extension.into(), transport);
    }

    /// 接続中の拡張 ID。ターゲット提供の有無は問わない。
    pub fn extension_ids(&self) -> Vec<String> {
        self.transports.keys().cloned().collect()
    }

    pub fn detach(&mut self, extension: &str) -> bool {
        self.transports.remove(extension);
        let removed = self.registry.remove(extension);
        self.prune_selection();
        removed
    }

    /// 閉じた接続を落とし、落とした拡張 ID を返す。
    pub fn purge_closed(&mut self) -> Vec<String> {
        let mut closed = Vec::new();
        for (extension, transport) in self.transports.iter_mut() {
            if transport.is_closed() {
                closed.push(extension.clone());
            }
        }
        for extension in &closed {
            self.transports.remove(extension);
            self.registry.remove(extension);
        }
        if !closed.is_empty() {
            self.prune_selection();
        }
        closed
    }

    /// Client へ出す選択肢。ローカル実行を必ず先頭に置く。
    pub fn catalog(&self) -> Vec<TargetEntry> {
        let mut entries = vec![local_target_entry()];
        entries.extend(self.registry.entries());
        entries
    }

    pub fn provider_of(&self, target_id: &str) -> Option<&str> {
        self.registry.provider_of(target_id)
    }

    /// Workspace の選択を変える。存在しない・停止中のターゲットは選ばせない。
    pub fn select(&mut self, workspace: &str, target_id: &str) -> Result<(), String> {
        if target_id == LOCAL_TARGET_ID {
            self.selection.clear(workspace);
            return Ok(());
        }
        if self.registry.provider_of(target_id).is_none() {
            return Err(format!(
                "target {target_id} is not provided by an extension"
            ));
        }
        let usable = self
            .registry
            .entries()
            .iter()
            .any(|entry| entry.target.target_id == target_id && entry.is_selectable());
        if !usable {
            return Err(format!("target {target_id} is not ready"));
        }
        self.selection.select(workspace, target_id);
        Ok(())
    }

    pub fn selected(&self, workspace: &str) -> &str {
        self.selection.selected(workspace)
    }

    /// 選択中のターゲットの振り分け先。
    pub fn route(&self, workspace: &str) -> TargetRoute {
        let selected = self.selection.selected(workspace);
        match self.registry.provider_of(selected) {
            Some(extension) => TargetRoute::Extension(extension.to_owned()),
            None => TargetRoute::Local,
        }
    }

    /// 拡張が提供するターゲットの作成。提供元の選択 UI は #634 で扱うため、
    /// 現時点では接続済みの拡張のうち ID 順で最初のものへ送る。
    pub fn create(&mut self, kind: &str, label: Option<&str>) -> Result<TargetDescriptor, String> {
        let extension = self
            .transports
            .keys()
            .next()
            .cloned()
            .ok_or_else(|| "no extension provides targets".to_owned())?;
        let mut params = json!({ "kind": kind });
        if let Some(label) = label {
            params["label"] = json!(label);
        }
        let value = self.request_via(&extension, target::CREATE_METHOD, params)?;
        self.refresh(&extension)?;
        serde_json::from_value(value["target"].clone())
            .map_err(|error| format!("sf.target.create result is invalid: {error}"))
    }

    pub fn destroy(&mut self, target_id: &str) -> Result<(), String> {
        self.request_with(target_id, target::DESTROY_METHOD, &target_params(target_id))?;
        if let Some(extension) = self.registry.provider_of(target_id).map(str::to_owned) {
            // 破棄後の状態を台帳へ反映する。取得に失敗しても破棄自体は成立している。
            let _ = self.refresh(&extension);
        }
        Ok(())
    }

    pub fn status(&mut self, target_id: &str) -> Result<TargetStatus, String> {
        let value =
            self.request_with(target_id, target::STATUS_METHOD, &target_params(target_id))?;
        parse::<TargetStatusResult>(value, target::STATUS_METHOD).map(|result| result.status)
    }

    pub fn ports(&mut self, target_id: &str) -> Result<Vec<TargetPort>, String> {
        let value =
            self.request_with(target_id, target::PORTS_METHOD, &target_params(target_id))?;
        parse::<TargetPortsResult>(value, target::PORTS_METHOD).map(|result| result.ports)
    }

    pub fn exec_start(&mut self, params: TargetExecStartParams) -> Result<String, String> {
        let target_id = params.target_id.clone();
        let value = self.request_with(&target_id, target::EXEC_START_METHOD, &params)?;
        parse::<TargetExecStartResult>(value, target::EXEC_START_METHOD)
            .map(|result| result.exec_id)
    }

    pub fn exec_cancel(&mut self, target_id: &str, exec_id: &str) -> Result<(), String> {
        let params = TargetExecCancelParams {
            target_id: target_id.to_owned(),
            exec_id: exec_id.to_owned(),
        };
        self.request_with(target_id, target::EXEC_CANCEL_METHOD, &params)
            .map(|_| ())
    }

    pub fn term_open(&mut self, params: TargetTermOpenParams) -> Result<String, String> {
        let target_id = params.target_id.clone();
        let value = self.request_with(&target_id, target::TERM_OPEN_METHOD, &params)?;
        parse::<TargetTermOpenResult>(value, target::TERM_OPEN_METHOD)
            .map(|result| result.terminal_id)
    }

    pub fn term_input(&mut self, params: TargetTermInputParams) -> Result<(), String> {
        let target_id = params.target_id.clone();
        self.request_with(&target_id, target::TERM_INPUT_METHOD, &params)
            .map(|_| ())
    }

    pub fn term_resize(&mut self, params: TargetTermResizeParams) -> Result<(), String> {
        let target_id = params.target_id.clone();
        self.request_with(&target_id, target::TERM_RESIZE_METHOD, &params)
            .map(|_| ())
    }

    pub fn term_close(&mut self, target_id: &str, terminal_id: &str) -> Result<(), String> {
        let params = TargetTermCloseParams {
            target_id: target_id.to_owned(),
            terminal_id: terminal_id.to_owned(),
        };
        self.request_with(target_id, target::TERM_CLOSE_METHOD, &params)
            .map(|_| ())
    }

    pub fn fs_read(&mut self, target_id: &str, path: &str) -> Result<TargetFsReadResult, String> {
        let params = TargetFsReadParams {
            target_id: target_id.to_owned(),
            path: path.to_owned(),
        };
        let value = self.request_with(target_id, target::FS_READ_METHOD, &params)?;
        parse(value, target::FS_READ_METHOD)
    }

    pub fn fs_write(
        &mut self,
        target_id: &str,
        path: &str,
        bytes_base64: &str,
    ) -> Result<(), String> {
        let params = TargetFsWriteParams {
            target_id: target_id.to_owned(),
            path: path.to_owned(),
            bytes_base64: bytes_base64.to_owned(),
        };
        self.request_with(target_id, target::FS_WRITE_METHOD, &params)
            .map(|_| ())
    }

    pub fn git_status(
        &mut self,
        target_id: &str,
        path: Option<&str>,
    ) -> Result<TargetGitStatusResult, String> {
        let params = TargetGitStatusParams {
            target_id: target_id.to_owned(),
            path: path.map(str::to_owned),
        };
        let value = self.request_with(target_id, target::GIT_STATUS_METHOD, &params)?;
        parse(value, target::GIT_STATUS_METHOD)
    }

    pub fn git_diff(
        &mut self,
        target_id: &str,
        path: Option<&str>,
        staged: bool,
    ) -> Result<TargetGitDiffResult, String> {
        let params = TargetGitDiffParams {
            target_id: target_id.to_owned(),
            path: path.map(str::to_owned),
            staged,
        };
        let value = self.request_with(target_id, target::GIT_DIFF_METHOD, &params)?;
        parse(value, target::GIT_DIFF_METHOD)
    }

    /// 拡張への直接呼び出し。`sf.ui.describe` など targetId を持たない操作用。
    pub fn extension_call(
        &mut self,
        extension: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        self.request_via(extension, method, params)
    }

    /// Host 内部からの生の呼び出し。`targetId` は params から読む。
    pub fn call_with_params(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<Value, TargetCallError> {
        let target_id = params
            .get("targetId")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(TargetCallError::MissingTarget)?
            .to_owned();
        self.request(&target_id, method, params)
            .map_err(TargetCallError::Failed)
    }

    fn request(&mut self, target_id: &str, method: &str, params: Value) -> Result<Value, String> {
        let extension = self
            .registry
            .provider_of(target_id)
            .ok_or_else(|| format!("target {target_id} is not provided by an extension"))?
            .to_owned();
        self.request_via(&extension, method, params)
    }

    fn request_with<T: serde::Serialize>(
        &mut self,
        target_id: &str,
        method: &str,
        params: &T,
    ) -> Result<Value, String> {
        let params =
            serde_json::to_value(params).map_err(|error| format!("{method} params: {error}"))?;
        self.request(target_id, method, params)
    }

    fn request_via(
        &mut self,
        extension: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        self.with_transport(extension, |transport| transport.call(method, params))?
    }

    fn prune_selection(&mut self) {
        let existing: BTreeSet<String> = self
            .registry
            .entries()
            .into_iter()
            .map(|entry| entry.target.target_id)
            .collect();
        self.selection
            .prune(|target_id| existing.contains(target_id));
    }
}

/// `targetId` だけを運ぶ params。1 メソッド 1 契約なので、対象の指定は必ず載せる。
fn target_params(target_id: &str) -> TargetParams {
    TargetParams {
        target_id: target_id.to_owned(),
    }
}

fn list_targets(transport: &mut dyn TargetTransport) -> Result<Vec<TargetDescriptor>, String> {
    let value = transport.call(target::LIST_METHOD, json!({}))?;
    parse::<TargetListResult>(value, target::LIST_METHOD).map(|result| result.targets)
}

fn parse<T: DeserializeOwned>(value: Value, method: &str) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| format!("{method} result is invalid: {error}"))
}

/// Host 内部からの呼び出しで起きる失敗。
pub enum TargetCallError {
    /// `targetId` が無い。
    MissingTarget,
    /// 振り分け先が無い、または送信に失敗した。
    Failed(String),
}
