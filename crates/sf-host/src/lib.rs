//! 実行資源を組み立て、接続とは独立して Runtime を所有する Host。
mod client;
mod invitation;
mod listening;
mod local;
mod profile;
mod remote_handler;
mod remote_targets;
pub use sf_host_platform::HostIdentity;
pub use invitation::{InvitationMaterial, InviteUrlError, write_invite_url_replacing};
pub use listening::{InviteListener, local_interfaces};
pub use local::run_managed_host;
pub use profile::{HostProfileInfo, host_profile_info, open_host_file, open_invite_link};
pub use remote_handler::HostRemoteHandler;
mod document;
pub use client::{BackendClient, ExtensionConnection};
pub use extension_targets::{
    JsonRpcTargetTransport, TargetEntry, TargetHostRoutes, TargetRoute, TargetRouter,
    TargetTerminalHost, TargetTransport,
};
pub use extension_v2::{V2Launch, V2Methods};
mod dispatch_error;
mod dispatch_policy;
mod extension_events;
mod extension_paths;
#[cfg(windows)]
mod extension_pty;
mod extension_routes;
mod extension_targets;
mod extension_v2;
mod extensions;
mod features;
mod host_terminals;
mod session_view;
mod workbench;
mod workspace;
/// Hostが提供する操作だけをペアリングで許可する。
pub fn supported_capabilities() -> sf_protocol::wire::CapabilitySet {
    use sf_protocol::wire::{CapabilityId, CapabilitySet, capability::*};
    CapabilitySet::try_new(
        [
            WORKSPACES,
            WORKSPACES_CONNECT,
            WORKSPACES_SWITCH,
            WORKSPACES_REGISTER,
            WORKSPACE_SYNC,
            WORKBENCH_WRITE,
            FILES_READ,
            FILES_WRITE,
            DOCUMENTS_READ,
            DOCUMENTS_WRITE,
            // 拡張イベントの配信可否（redaction）と Git 操作の承認を判断する wire capability。
            sf_protocol::wire::capability::WORKSPACE_GIT_READ,
            sf_protocol::wire::capability::WORKSPACE_GIT_WRITE,
            "workspace.process.read",
            "workspace.process.control",
            "workspace.terminal",
            EXTENSIONS_READ,
            EXTENSIONS_MANAGE,
            EXTENSIONS_EXECUTE,
        ]
        .map(|name| CapabilityId::try_new(name).expect("built-in capability")),
    )
    .expect("bounded capabilities")
}

use sf_host_platform::LocalWorkspaceRepository;
use sf_host_runtime::{
    BackendService, BackendServiceError, BackendState, EmbeddedClient, WorkspaceRegistration,
};
use sf_protocol::wire::{SessionId, WorkspaceId};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone)]
pub struct BackendHost {
    inner: Arc<HostInner>,
}

pub(crate) struct HostInner {
    service: BackendService,
    workspaces: Arc<Mutex<HashMap<PathBuf, WorkspaceId>>>,
    next_session: AtomicU64,
    state_directory: Option<PathBuf>,
    store: Option<Mutex<sf_host_platform::WorkspaceStore>>,
    /// 導入済み拡張の目録。state directory が無い Host は持たない。
    extensions: Arc<crate::extensions::HostExtensions>,
    /// `snowfairy.extension.paths` を宣言した拡張。resource の path 解決にだけ使う。
    path_resolver: Option<String>,
    /// その契約を宣言した全 package。イベント redaction の対象。
    path_extension_ids: Vec<String>,
    /// 拡張の有効状態と実行中のプロセスは Host 起動時に固定する。
    extension_host: Option<sf_host_extension_runtime::supervisor::ExtensionSupervisor>,
    #[cfg(windows)]
    extension_pty: Arc<crate::extension_pty::PtyBroker>,
    extension_contributions: Vec<crate::extensions::StartupContribution>,
    extension_data_active: Vec<String>,
    extension_runtime_ids: Vec<String>,
    extension_startup_errors: std::collections::BTreeMap<String, String>,
    /// Host 自身と Host が spawn したプロセスのレジストリ。
    processes: Arc<dyn sf_protocol::process::ProcessRegistry>,
    /// Host が直接所有する Terminal。拡張 PTY とは別のレジストリで、Host の
    /// `TerminalService` だけが保持する。session の終了と Workspace の破棄で回収する。
    terminals: Arc<sf_host_local_terminal::TerminalService>,
    /// 実行ターゲットの台帳と Workspace ごとの選択。ローカル実行と v2 拡張の
    /// ターゲットを同じ操作で扱うための唯一の入口。
    targets: Arc<Mutex<crate::extension_targets::TargetRouter>>,
    /// コマンド実行の対応表。`workspace.targets.exec.*` の読み取り位置を保持する。
    exec_sessions: Arc<Mutex<crate::extension_targets::ExecSessions>>,
    /// 接続済み v2 拡張の独自メソッド宣言。`sf.ui` のアクション実行時に効果を参照する。
    v2_methods: crate::extension_v2::V2Methods,
}

impl HostInner {
    /// パスから永続 ID を得る。state directory が無い場合はパスから導出する。
    fn workspace_id(&self, root: &Path) -> Result<WorkspaceId, BackendServiceError> {
        let Some(store) = &self.store else {
            return Ok(workspace_id_for_root(root));
        };
        let store = store.lock().map_err(|_| BackendServiceError::Unavailable)?;
        let record = store
            .register(root)
            .map_err(|_| BackendServiceError::Unavailable)?;
        WorkspaceId::try_new(record.id).map_err(|_| BackendServiceError::Unavailable)
    }
}

/// state directory が無い場合の暫定 ID。パスから導出し、再起動しても同じ値になる。
fn workspace_id_for_root(root: &Path) -> WorkspaceId {
    use sha2::{Digest, Sha256};
    let key = format!("{:x}", Sha256::digest(root.as_os_str().as_encoded_bytes()));
    WorkspaceId::try_new(format!("workspace-{key}")).expect("bounded workspace id")
}

impl sf_host_remote::WorkspaceResolver for BackendHost {
    fn host_id(&self) -> Option<String> {
        BackendHost::host_id(self)
    }

    fn host_name(&self) -> Option<String> {
        BackendHost::host_name(self)
    }

    fn primary_workspace(&self) -> Option<WorkspaceId> {
        self.default_workspace()
    }

    fn contains(&self, workspace_id: &WorkspaceId) -> bool {
        self.workspace_exists(workspace_id)
    }
}

impl BackendHost {
    pub fn workspaces(&self) -> Arc<dyn ::sf_protocol::workspace::WorkspaceRepository> {
        BackendClient::from(self.clone()).workspaces()
    }
    pub fn documents(&self) -> Arc<dyn ::sf_protocol::document::DocumentConnection> {
        BackendClient::from(self.clone()).documents()
    }
    /// Workspace の view state を Session 間で共有する接続。
    #[cfg(not(target_arch = "wasm32"))]
    pub fn session_view(&self) -> Arc<dyn ::sf_protocol::workbench::SessionViewConnection> {
        BackendClient::from(self.clone()).session_view()
    }
    pub fn service(&self) -> BackendService {
        self.inner.service.clone()
    }

    /// 有効状態の設定とは別に、現在の拡張ホストの実行状態を返す。
    pub fn extension_host_status(
        &self,
    ) -> Option<sf_host_extension_runtime::supervisor::SupervisorStatus> {
        self.inner.extension_host.as_ref().map(|host| host.status())
    }

    /// 呼び出し元の認可は transport が行う。実行中の契約宣言を必ず確認する。
    pub fn dispatch_extension(
        &self,
        request: &sf_protocol::wire::HostExtensionDispatchRequest,
        session: &sf_protocol::wire::SessionId,
        workspace: &sf_protocol::wire::WorkspaceId,
    ) -> Result<sf_protocol::wire::HostExtensionDispatchResponse, String> {
        self.inner.dispatch_extension(request, session, workspace)
    }

    fn extension_session_disconnected(
        &self,
        session: &sf_protocol::wire::SessionId,
        workspace: &sf_protocol::wire::WorkspaceId,
    ) {
        if let Some(host) = &self.inner.extension_host {
            host.session_disconnected(sf_host_extension_runtime::InvocationContext {
                session: session.as_str().to_owned(),
                workspace: workspace.as_str().to_owned(),
            });
        }
    }

    /// 署名不正や旧形式など、起動時に検証できなかった拡張。
    pub fn extension_startup_errors(&self) -> &std::collections::BTreeMap<String, String> {
        &self.inner.extension_startup_errors
    }

    pub fn register_workspace(&self, root: &Path) -> Result<WorkspaceId, BackendServiceError> {
        if let Some(id) = self
            .inner
            .workspaces
            .lock()
            .map_err(|_| BackendServiceError::Unavailable)?
            .get(root)
            .cloned()
        {
            return Ok(id);
        }
        let root = root
            .canonicalize()
            .map_err(|_| BackendServiceError::Unavailable)?;
        let mut workspaces = self
            .inner
            .workspaces
            .lock()
            .map_err(|_| BackendServiceError::Unavailable)?;
        if let Some(workspace_id) = workspaces.get(&root) {
            return Ok(workspace_id.clone());
        }
        if !root.is_dir() {
            return Err(BackendServiceError::Unavailable);
        }
        let workspace_id = self.inner.workspace_id(&root)?;
        let mut registration = WorkspaceRegistration::new(
            workspace_id.clone(),
            root.file_name().unwrap_or_default().to_string_lossy(),
            root.clone(),
            Arc::new(LocalWorkspaceRepository::new(root.clone())),
        )
        .with_search(Arc::new(sf_host_platform::LocalWorkspaceSearchBackend))
        .with_processes(self.inner.processes.clone());
        if let Some(directory) = &self.inner.state_directory {
            let path = directory
                .join("workbench")
                .join(format!("{}.json", workspace_id.as_str()));
            registration = registration.with_workbench_persistence(Arc::new(
                sf_host_platform::LocalWorkbenchStore::new(path),
            ));
        }
        self.inner.service.register_workspace(registration)?;
        workspaces.insert(root.clone(), workspace_id.clone());
        Ok(workspace_id)
    }

    /// 接続先 Workspace を指定しなかった Client に提示する既定 Workspace。
    pub fn default_workspace(&self) -> Option<WorkspaceId> {
        if let Some(store) = &self.inner.store
            && let Ok(store) = store.lock()
            && let Ok(Some(record)) = store.primary()
            && let Ok(id) = WorkspaceId::try_new(record.id)
        {
            return Some(id);
        }
        let workspaces = self.inner.workspaces.lock().ok()?;
        workspaces
            .values()
            .min_by(|left, right| left.as_str().cmp(right.as_str()))
            .cloned()
    }

    /// Host の永続的な同一性。state directory が無い場合は `None`。
    pub fn host_id(&self) -> Option<String> {
        let store = self.inner.store.as_ref()?;
        let store = store.lock().ok()?;
        store.host_id().ok()
    }

    /// 利用者へ表示する Host 名。
    pub fn host_name(&self) -> Option<String> {
        Some(sf_host_platform::host_name().to_owned())
    }

    /// `snowfairy.extension.paths` を宣言した全 package id。イベント redaction の対象。
    pub(crate) fn path_extension_ids(&self) -> Vec<String> {
        self.inner.path_extension_ids.clone()
    }

    /// 操作が必要とする能力。承認の照合は dispatch 側で行う。
    pub(crate) fn dispatch_capability(
        &self,
        request: &sf_protocol::wire::HostExtensionDispatchRequest,
    ) -> Result<Option<String>, String> {
        self.inner.extensions.required_capability(request)
    }

    /// 実行時と同じ形（`workspace_id` / `root` を Host が補う）へ整えた dispatch 要求。
    ///
    /// Session の認可・package の承認・実行で同じ要求を使う。payload の条件付き能力は
    /// この正規化後の値で判定するため、呼び出し元が workspace を偽装して認可を
    /// すり抜けることはできない。
    pub(crate) fn normalize_dispatch_request(
        &self,
        request: &sf_protocol::wire::HostExtensionDispatchRequest,
        workspace: &WorkspaceId,
    ) -> Result<sf_protocol::wire::HostExtensionDispatchRequest, String> {
        self.inner.workspace_dispatch_request(request, workspace)
    }

    /// 絶対 path を返す操作か。package の宣言だけを見る。
    pub(crate) fn requires_manage(&self, id: &str, operation: &str) -> Result<bool, String> {
        self.inner.extensions.requires_manage(id, operation)
    }

    /// Workspace ID が Host に登録されているか。
    pub fn workspace_exists(&self, workspace_id: &WorkspaceId) -> bool {
        if let Some(store) = &self.inner.store
            && let Ok(store) = store.lock()
            && let Ok(records) = store.list()
        {
            return records
                .iter()
                .any(|record| record.id == workspace_id.as_str());
        }
        self.inner
            .workspaces
            .lock()
            .map(|workspaces| workspaces.values().any(|known| known == workspace_id))
            .unwrap_or(false)
    }

    /// 既定 Workspace へ接続する。
    pub fn connect(&self, root: &Path) -> Result<EmbeddedClient, BackendServiceError> {
        let workspace_id = self.register_workspace(root)?;
        self.connect_workspace(workspace_id)
    }

    pub(crate) fn connect_workspace(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<EmbeddedClient, BackendServiceError> {
        let sequence = self.inner.next_session.fetch_add(1, Ordering::Relaxed);
        let session_id =
            SessionId::try_new(format!("desktop-{sequence}")).expect("bounded session id");
        EmbeddedClient::connect(self.service(), session_id, workspace_id)
    }

    pub fn processes(&self) -> Arc<dyn sf_protocol::process::ProcessConnection> {
        BackendClient::from(self.clone()).processes()
    }
    /// Host が所有する Terminal。Desktop の in-process 接続とリモート接続で共有する。
    pub fn terminals(&self) -> Arc<dyn sf_protocol::terminal::TerminalBackend> {
        BackendClient::from(self.clone()).terminals()
    }

    pub(crate) fn terminals_service(&self) -> Arc<sf_host_local_terminal::TerminalService> {
        Arc::clone(&self.inner.terminals)
    }

    /// 登録済み Workspace の Host 上の root。Terminal の path 解決に使う。
    pub(crate) fn workspace_root(&self, workspace: &WorkspaceId) -> Option<PathBuf> {
        self.inner
            .workspaces
            .lock()
            .ok()?
            .iter()
            .find(|(_, id)| *id == workspace)
            .map(|(root, _)| root.clone())
    }

    /// 導入済み拡張の目録を宣言として返す。Host の state directory が正本。
    pub fn extensions(&self) -> Result<sf_protocol::wire::HostExtensionsListResponse, String> {
        let mut response = self.inner.extensions.list()?;
        let status = self.extension_host_status();
        let active = match &status {
            Some(sf_host_extension_runtime::supervisor::SupervisorStatus::Running {
                active, ..
            }) => active.clone(),
            _ => Vec::new(),
        };
        for entry in &mut response.extensions {
            entry.active = if self.inner.extension_data_active.contains(&entry.id) {
                Some(true)
            } else if self.inner.extension_runtime_ids.contains(&entry.id) {
                match &status {
                    Some(sf_host_extension_runtime::supervisor::SupervisorStatus::Starting) => None,
                    _ => Some(active.contains(&entry.id)),
                }
            } else {
                Some(false)
            };
        }
        response.contributions = self
            .inner
            .extension_contributions
            .iter()
            .filter(|item| item.available(&active))
            .map(|item| item.payload.clone())
            .collect();
        Ok(response)
    }

    /// 実行ターゲットの台帳と Workspace ごとの選択。ローカル実行と v2 拡張が提供する
    /// ターゲットを同じ操作で扱うための Host の入口。
    pub fn targets(&self) -> Arc<Mutex<TargetRouter>> {
        Arc::clone(&self.inner.targets)
    }

    /// 接続済み v2 拡張の独自メソッド宣言。`sf.ui` のアクション実行時に効果を参照する。
    pub fn v2_methods(&self) -> V2Methods {
        self.inner.v2_methods.clone()
    }

    /// コマンド実行の対応表。`workspace.targets.exec.*` の読み取り位置を保持する。
    pub(crate) fn exec_sessions(&self) -> Arc<Mutex<crate::extension_targets::ExecSessions>> {
        Arc::clone(&self.inner.exec_sessions)
    }

    /// `.snowfairy` package を読み込み、目録へ宣言を登録する。
    ///
    /// Host の管理操作であり、リモートの Client には公開しない。反映（有効な拡張の
    /// 読み込み）は入口の再起動で行う。
    pub fn install_extension(
        &self,
        package: &Path,
        enabled: bool,
    ) -> Result<sf_host_extensions_entry::InstallOutcome, String> {
        self.inner.extensions.install(package, enabled)
    }

    /// 拡張を有効化・無効化する。反映は入口の再起動で行う。
    pub fn set_extension_enabled(
        &self,
        id: &str,
        enabled: bool,
    ) -> Result<Option<sf_host_extensions_entry::Registration>, String> {
        self.inner.extensions.set_enabled(id, enabled)
    }

    pub fn extension_capabilities(
        &self,
        id: &str,
    ) -> Result<sf_protocol::wire::HostExtensionCapabilitiesResponse, String> {
        self.inner.extensions.capabilities(id)
    }

    pub fn set_extension_capability(
        &self,
        request: &sf_protocol::wire::HostExtensionSetCapabilityRequest,
    ) -> Result<sf_protocol::wire::HostExtensionSetCapabilityResponse, String> {
        match request.capability.as_str() {
            "process.pty" if request.version == "1.0.0" => {
                #[cfg(windows)]
                self.inner.extension_pty.set_approval(
                    &request.id,
                    request.approved,
                    &request.manifest_digest,
                )?;
                #[cfg(not(windows))]
                {
                    if request.approved {
                        return Err("この Host は PTY 能力を提供していません".into());
                    }
                    let id = sf_host_extensions_entry::ExtensionPackageId::try_new(&request.id)
                        .map_err(|error| error.to_string())?;
                    let capability =
                        sf_host_extensions_entry::ContractId::try_new(&request.capability)
                            .map_err(|error| error.to_string())?;
                    self.inner.extensions.revoke_capability(&id, &capability)?;
                }
            }
            // package が宣言した能力は拡張単位で承認する。宣言の検証は
            // `set_capability_approval` が manifest と照合して行う。
            _ => self.inner.extensions.set_capability_approval(
                &request.id,
                &request.capability,
                &request.version,
                request.approved,
                &request.manifest_digest,
            )?,
        }
        Ok(sf_protocol::wire::HostExtensionSetCapabilityResponse {
            id: request.id.clone(),
            manifest_digest: request.manifest_digest.clone(),
            capability: request.capability.clone(),
            version: request.version.clone(),
            approved: request.approved,
        })
    }

    /// 導入済み package を取り除く。拡張データは残す。
    ///
    /// 同梱拡張（`bundled`）は `BUNDLED_EXTENSION` の code を含む error で拒否される（#463）。
    pub fn remove_extension(&self, id: &str) -> Result<(), String> {
        self.inner.extensions.remove(id)
    }
}

mod startup;
