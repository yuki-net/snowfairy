//! ブラウザーでDesktop UIを起動する境界。

use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    sync::Arc,
};

use sf_app_core::client_state::{
    ConversationRepository, PanelsSession, SettingsSession, WorkspaceDialog, WorkspaceRepository,
    WorkspaceStateRepository,
};
use sf_editor::state::{ConversationSession, EditorSession};
use sf_protocol::document::DocumentConnection;
use sf_protocol::settings::SettingsRepository;
use sf_protocol::terminal::TerminalBackend;
use sf_terminal::state::TerminalSession;
use wasm_bindgen::prelude::*;

use sf_app_workbench::ui::{DesktopServices, InitialView};

thread_local! {
    /// このページが接続した Host URL。設定の接続ページが読み取る。
    static CONNECTED_HOST_URL: RefCell<Option<String>> = const { RefCell::new(None) };
}

thread_local! {
    static APPLICATION: RefCell<Option<gpui_preview::ApplicationHandle>> = const { RefCell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

/// Workspace 切替や URL 通知を共通 UI から呼べるようにする。
fn install_bridge() {
    sf_app_workbench::ui::web_bridge::install(sf_app_workbench::ui::web_bridge::WebBridge {
        host_sessions,
        workspace_switched: notify_workspace_switched,
    });
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn is_ready() -> bool {
    READY.with(Cell::get)
}

/// 接続中の Host/Workspace 識別子と切り替え候補を JSON で返す。
#[wasm_bindgen::prelude::wasm_bindgen(js_name = connectionInfo)]
pub fn connection_info() -> Option<String> {
    sf_app_core::client_state::web_host::connection_info()
        .and_then(|info| serde_json::to_string(&info).ok())
}

/// Hostの設定が渡された場合はHostへ接続し、無ければメモリー上のWorkspaceで起動する。
/// pairingで新しいcredentialが発行された場合だけ、保存用に返す。
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn start(
    backend_preference: &str,
    url: Option<String>,
    workspace: Option<String>,
    token: Option<String>,
    credential: Option<String>,
    client_id: String,
    host: Option<String>,
) -> Result<Option<String>, JsValue> {
    console_error_panic_hook::set_once();
    install_bridge();
    let Some(url) = url else {
        return start_without_host(backend_preference);
    };
    if url.trim().is_empty() {
        return start_without_host(backend_preference);
    }
    CONNECTED_HOST_URL.with(|current| *current.borrow_mut() = Some(url.clone()));
    // 接続先はページの invite fragment から渡される。
    let endpoint = web_endpoint(host).map_err(|error| JsValue::from_str(&error))?;
    let credential = sf_app_core::client_state::web_host::connect(
        sf_app_core::client_state::web_host::HostConfig {
            url,
            endpoint,
            workspace: workspace.unwrap_or_default(),
            client_id,
            token,
            credential,
        },
    )
    .await
    .map_err(|error| JsValue::from_str(&error))?;
    launch_host(backend_preference).map_err(|error| JsValue::from_str(&error))?;
    Ok(credential)
}

fn web_endpoint(
    host: Option<String>,
) -> Result<sf_app_core::client_state::web_host::WebEndpoint, String> {
    let host = host
        .filter(|host| !host.trim().is_empty())
        .ok_or("接続先の host:port がありません")?;
    sf_app_core::client_state::web_host::WebEndpoint::from_host(&host)
}

fn start_without_host(backend_preference: &str) -> Result<Option<String>, JsValue> {
    if !demo_requested() {
        return Err(JsValue::from_str(
            "Host URL を指定してください。Workspace ID を省略した場合は接続時に primary Workspace を取得します。デモは ?demo=1 で起動できます。",
        ));
    }
    start_prototype(backend_preference).map_err(|error| JsValue::from_str(&error))?;
    Ok(None)
}

fn demo_requested() -> bool {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .is_some_and(|search| {
            search
                .trim_start_matches('?')
                .split('&')
                .any(|param| param == "demo=1")
        })
}

/// 切替後の接続情報をページへ渡し、URL と保存済みの選択を更新させる。
fn notify_workspace_switched() {
    let Some(info) = sf_app_core::client_state::web_host::connection_info() else {
        return;
    };
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(detail) = serde_json::to_string(&info) else {
        return;
    };
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&JsValue::from_str(&detail));
    if let Ok(event) =
        web_sys::CustomEvent::new_with_event_init_dict("snowfairy:workspace-switched", &init)
    {
        let _ = window.dispatch_event(&event);
    }
}

fn start_prototype(backend_preference: &str) -> Result<(), String> {
    let backend = Arc::new(crate::prototype::PrototypeBackend::new());
    let root = crate::prototype::workspace_root();
    launch(
        backend,
        &root,
        Some(root.join("README.md")),
        backend_preference,
    )
}

fn launch<T>(
    backend: Arc<T>,
    root: &Path,
    initial: Option<PathBuf>,
    backend_preference: &str,
) -> Result<(), String>
where
    T: WorkspaceRepository
        + WorkspaceDialog
        + WorkspaceStateRepository
        + DocumentConnection
        + TerminalBackend
        + ConversationRepository
        + SettingsRepository
        + Send
        + Sync
        + 'static,
{
    let mut session = EditorSession::new_empty(
        backend.clone(),
        backend.clone(),
        backend.clone(),
        backend.clone(),
    );
    session
        .open_workspace(root.to_path_buf())
        .map_err(|error| error.to_string())?;
    let conversation = ConversationSession::new(backend.clone(), session.snapshot());
    if let Some(path) = initial {
        let _ = session.open_path(path);
    }
    let settings = SettingsSession::load(backend.clone()).map_err(|error| error.to_string())?;
    let services = DesktopServices::new(
        TerminalSession::new(backend.clone()),
        conversation,
        settings,
    );
    run(session, services, backend_preference);
    Ok(())
}

/// Host へ接続済みの状態から UI の Session 一式を組み立てる。
///
/// Workspace 切替後にここで Root を作り直すため、Web 接続情報の供給元も
/// ここで設定し、切替後も接続ページを表示できるようにする。
pub(crate) fn host_sessions() -> Result<(EditorSession, DesktopServices), String> {
    let backend = Arc::new(sf_app_core::client_state::web_host::WebBackend);
    let workbench_watch = sf_app_core::client_state::WorkbenchWatch::new();
    sf_app_core::client_state::web_host::bind_workbench_watch(workbench_watch.clone());
    let root = PathBuf::from(sf_app_core::client_state::web_host::ROOT);
    let mut session = EditorSession::new_empty(
        backend.clone(),
        backend.clone(),
        backend.clone(),
        backend.clone(),
    );
    session
        .open_workspace(root.clone())
        .map_err(|error| error.to_string())?;
    let conversation = ConversationSession::new(backend.clone(), session.snapshot());
    if let Some(snapshot) = sf_app_core::client_state::web_host::restore_snapshot(root) {
        session
            .restore_snapshot(snapshot)
            .map_err(|error| error.to_string())?;
    } else if let Some(path) = sf_app_core::client_state::web_host::initial_path() {
        let _ = session.open_path(path);
    }
    let settings = SettingsSession::load(backend.clone()).map_err(|error| error.to_string())?;
    if let Err(error) = sf_app_core::client_state::web_host::bind_extension_contributions(&settings)
    {
        web_sys::console::warn_1(&format!("拡張宣言を登録できません: {error}").into());
    }
    let terminal: Arc<dyn TerminalBackend> =
        Arc::new(crate::terminal_backend::ExtensionTerminalBackend);
    let mut services = DesktopServices::new(TerminalSession::new(terminal), conversation, settings)
        .with_panels_session(PanelsSession::new(Arc::new(
            sf_app_core::client_state::web_host::WebPanels,
        )))
        .with_extension_terminal(true)
        // Host から確定した Workbench を UI へ live 反映する。
        .with_workbench_watch(workbench_watch);
    // 表示用の Workspace 名と切替候補は既存の ConnectionInfo をそのまま使う。
    if let Some(info) = sf_app_core::client_state::web_host::connection_info() {
        services = services.with_connection_identity(sf_app_workbench::ui::ConnectionIdentity {
            host_name: Some(info.host_name),
            host_id: info.host_id,
            // Web は接続に使った URL を Host 名として持つため、別の接続先を出さない。
            address: None,
            workspace_name: Some(info.workspace_name),
            workspace_id: Some(info.workspace_id),
            can_switch: info.can_switch,
            workspaces: info
                .workspaces
                .into_iter()
                .map(|workspace| sf_app_workbench::ui::WorkspaceOption {
                    id: workspace.id,
                    name: workspace.name,
                })
                .collect(),
        });
    }
    // 接続側が受けた共有 view state を、UI と同じ watch で適用する。
    services = services.with_session_view(sf_app_core::client_state::SessionViewHandle::new(
        sf_app_core::client_state::web_host::session_view_watch(),
    ));
    Ok((session, services))
}

fn launch_host(backend_preference: &str) -> Result<(), String> {
    let (session, services) = host_sessions()?;
    run(session, services, backend_preference);
    Ok(())
}

fn run(session: EditorSession, services: DesktopServices, backend_preference: &str) {
    let handle = crate::startup::run_web(
        session,
        services,
        InitialView::default(),
        sf_app_workbench::ui::web_fonts(),
        backend_preference,
        || READY.with(|ready| ready.set(true)),
    );
    APPLICATION.with(|application| *application.borrow_mut() = Some(handle));
}
