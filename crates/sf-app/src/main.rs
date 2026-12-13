mod connection;
mod desktop;
mod extension_dispatch;
mod extension_poll;
mod install;
mod scheme;
mod update_fetch;
mod updater;
mod web_access;
#[cfg(target_os = "windows")]
mod window_platform;
mod workspace_dialog;

use std::sync::Arc;
use std::time::Duration;

use sf_app_persistence::{
    HostConversationRepository, LocalConversationRepository, LocalUserSettingsRepository,
    LocalWorkspaceStateRepository,
};
use sf_editor::state::{ConversationSession, EditorSession};
use sf_files::ProcessSession;
use sf_terminal::state::TerminalSession;
use sf_workspace::client_state::{ConversationRepository, PanelsSession, SettingsSession};

/// Starts the Desktop Client. Host関連のモード (--managed-host / --task-worker) は
/// `snowfairy-host.exe` が担当するため、このbinaryでは処理しない。
fn main() {
    let arguments = std::env::args_os().collect::<Vec<_>>();
    // 招待リンクをクリックで開けるよう、この binary を scheme の担当として登録する。
    // 失敗しても起動は続ける（登録できなくても貼り付けからは接続できる）。
    if let Err(error) = scheme::ensure_registered() {
        eprintln!("招待リンクの登録に失敗しました: {error}");
    }
    let Some(startup) = connection::Startup::open(&arguments).unwrap_or_else(|error| {
        let error = connection_hint(&error);
        if arguments
            .iter()
            .any(|argument| argument == "--connect-host")
        {
            rfd::MessageDialog::new()
                .set_title("Hostに接続できません")
                .set_description(&error)
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        eprintln!("Host接続に失敗しました: {error}");
        std::process::exit(1);
    }) else {
        return;
    };
    let mut host_profile = startup.connection.clone();
    let is_remote = startup.root.is_some();
    let host = startup.backend;
    let state = Arc::new(LocalWorkspaceStateRepository::new(
        startup.directory.join("session-v1.txt"),
    ));
    let mut session = if let Some(root) = startup.root.as_ref() {
        use sf_workspace::client_state::WorkspaceStateRepository;
        let mut session = EditorSession::new_empty(
            host.workspaces(),
            Arc::new(workspace_dialog::RemoteWorkspaceDialog(root.clone())),
            state.clone(),
            host.documents(),
        );
        let restored = state.load().unwrap_or_else(|error| {
            eprintln!("復元状態を読み込めません: {error}");
            std::process::exit(1);
        });
        if let Some(snapshot) = restored {
            session.restore_snapshot(snapshot).unwrap_or_else(|error| {
                eprintln!("Remoteの復元に失敗しました: {error}");
                std::process::exit(1);
            });
        } else {
            session
                .open_workspace(root.clone())
                .unwrap_or_else(|error| {
                    eprintln!("Remoteを開けません: {error}");
                    std::process::exit(1);
                });
        }
        session
    } else {
        EditorSession::new(
            host.workspaces(),
            Arc::new(workspace_dialog::NativeWorkspaceDialog),
            state,
            host.documents(),
        )
    };
    if let Some(index) = option_index(&arguments, "--workspace") {
        let Some(root) = arguments.get(index + 1).map(std::path::PathBuf::from) else {
            eprintln!(
                "Usage: {} --workspace <directory>",
                sf_protocol::app_identity::DESKTOP.binary_name
            );
            std::process::exit(2);
        };
        let should_open = session
            .workspace_root()
            .map(|current| !same_workspace(current, &root))
            .unwrap_or(true);
        if should_open && let Err(error) = session.open_workspace(root) {
            eprintln!("Workspace open failed: {error}");
            std::process::exit(1);
        }
    }
    let local_conversations = Arc::new(LocalConversationRepository::new(
        startup.directory.join("conversations-v1.json"),
    ));
    let workbench_watch = sf_workspace::client_state::WorkbenchWatch::new();
    // Workspace view の共有は接続時に遅延して購読する。Workspace を持たない Window でも
    // 後から Workspace を開いたときに同じ SessionViewSync を使えるよう常に作る。
    let session_view = sf_workspace::client_state::SessionViewHandle::new(std::sync::Arc::new(
        sf_workspace::client_state::SessionViewSync::new(
            host.session_view(),
            sf_workspace::client_state::SessionViewWatch::new(),
        ),
    ));
    // Workbench 共有は起動時の Workspace に依存させない。Workspace を持たない Window でも
    // 後から開いた Workspace で最初の snapshot が set_workspace を呼び、同期を開始する。
    let conversation_repository: Arc<dyn ConversationRepository> =
        Arc::new(HostConversationRepository::new(
            local_conversations,
            host.workbench(),
            workbench_watch.clone(),
        ));
    let mut conversation_session =
        ConversationSession::new(conversation_repository, session.snapshot());
    if let Some(root) = session.workspace_root().map(ToOwned::to_owned)
        && conversation_session.load_error().is_none()
        && conversation_session
            .active_record()
            .is_some_and(|record| record.workspace.root.as_ref() != Some(&root))
        && let Err(error) = conversation_session.open_project(&mut session, root)
    {
        eprintln!("Project/Conversationの復元に失敗しました: {error}");
    }
    let settings_session = SettingsSession::load(Arc::new(
        LocalUserSettingsRepository::in_directory(&startup.directory),
    ))
    .unwrap_or_else(|error| {
        eprintln!("Global settings load failed: {error}");
        SettingsSession::load(Arc::new(LocalUserSettingsRepository::new(
            std::env::temp_dir().join("snowfairy-settings-fallback.json"),
        )))
        .expect("temporary global settings must be available")
    });
    if let Err(error) = conversation_session.restore_matching_workspace(&mut session) {
        eprintln!("Conversation restore failed: {error}");
    }
    if let Some(index) = option_index(&arguments, "--open-file") {
        let Some(path) = arguments.get(index + 1).map(std::path::PathBuf::from) else {
            eprintln!(
                "Usage: {} --open-file <path>",
                sf_protocol::app_identity::DESKTOP.binary_name
            );
            std::process::exit(2);
        };
        let path = if path.is_absolute() {
            path
        } else {
            session
                .workspace_root()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join(path)
        };
        if let Err(error) = session.open_path(path) {
            eprintln!("File open failed: {error}");
            std::process::exit(1);
        }
    }
    if let Some(warning) = session.restore_warning() {
        eprintln!("{warning}");
    }
    if let Some(root) = session.workspace_root() {
        host.register_workspace(root)
            .expect("Workspace registration must succeed");
    }
    if host_profile.is_none() {
        host_profile = host.host_info();
    }
    // Host の識別情報が無い remote でも、接続ごとの views ディレクトリを
    // scope にして別 Host の宣言を混ぜない。
    let cache_scope = Some(
        host_profile
            .as_ref()
            .map(|info| info.host_id.clone().unwrap_or_else(|| info.name.clone()))
            .unwrap_or_else(|| {
                if is_remote {
                    format!("state:{}", startup.directory.display())
                } else {
                    "local".to_owned()
                }
            }),
    );
    let declaration_cache = sf_workspace::client_state::DeclarationCache::scoped(
        std::sync::Arc::new(sf_app_persistence::LocalDeclarationCacheRepository::user_default()),
        cache_scope,
    );
    let extension_dispatch: std::sync::Arc<dyn sf_workspace::client_state::ExtensionDispatch> =
        std::sync::Arc::new(extension_dispatch::DesktopExtensionDispatch::new(
            host.clone(),
            !is_remote,
        ));
    let local_processes = sf_host_local_process::LocalProcessRegistry::new(
        sf_protocol::process::ProcessOrigin::Desktop,
    );
    let terminal_backend: Arc<dyn sf_protocol::terminal::TerminalBackend> = host.terminals();
    let terminal_session = TerminalSession::new(terminal_backend);

    let show_terminal = arguments.iter().any(|value| value == "--show-terminal");
    let initial_view = sf_app::ui::InitialView {
        empty_window: false,
        native_window_smoke: arguments.iter().any(|value| value == "--window-host-smoke"),
        show_terminal,
    };
    let connection_identity = host_profile
        .map(|info| sf_app::ui::ConnectionIdentity {
            host_name: Some(info.name),
            host_id: info.host_id,
            address: info.address,
            ..Default::default()
        })
        .or_else(|| {
            (!is_remote).then(|| sf_app::ui::ConnectionIdentity {
                host_name: Some("Local Host".to_owned()),
                ..Default::default()
            })
        });
    let poll_cache = declaration_cache.clone();
    let mut desktop_services = sf_app::ui::DesktopServices::new(
        terminal_session,
        conversation_session,
        settings_session.clone(),
    )
    .with_extensions({
        let dispatch = extension_dispatch.clone();
        move || vec![sf_app_extensions::git(dispatch.clone())]
    })
    .with_declaration_cache(declaration_cache)
    .with_extension_terminal(true)
    .with_workbench_watch(workbench_watch)
    .with_session_view(session_view)
    .with_extension_loader({
        let host = host.clone();
        move |workspace, generation, contributions, cancelled| {
            let host = host.clone();
            let declaration_cache = poll_cache.clone();
            let _worker = std::thread::spawn(move || {
                extension_poll::run(
                    contributions,
                    generation,
                    cancelled,
                    Duration::from_secs(2),
                    Some(declaration_cache),
                    || {
                        sf_protocol::wire::WorkspaceId::try_from(&workspace)
                            .map_err(|error| error.to_string())
                            .and_then(|workspace| {
                                host.extensions(workspace)
                                    .map_err(|error| error.to_string())
                            })
                    },
                );
            });
        }
    })
    .with_extension_manager({
        let host = host.clone();
        move |workspace, id, enabled| {
            let workspace = sf_protocol::wire::WorkspaceId::try_from(&workspace)
                .map_err(|error| error.to_string())?;
            host.set_extension_enabled(workspace, id, enabled)
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
    })
    .with_extension_capability_manager({
        let host = host.clone();
        move |workspace, id, action| {
            let workspace = sf_protocol::wire::WorkspaceId::try_from(&workspace)
                .map_err(|error| error.to_string())?;
            if let Some(action) = action {
                host.set_extension_capability(workspace.clone(), action)
                    .map_err(|error| error.to_string())?;
            }
            host.extension_capabilities(workspace, id)
                .map_err(|error| error.to_string())
        }
    })
    .with_process_session(ProcessSession::new(host.processes(), {
        let local: Arc<dyn sf_protocol::process::ProcessRegistry> = local_processes;
        Some(local)
    }))
    .with_panels_session(PanelsSession::new(host.panels()))
    .with_host_connector(move || connection::open_picker(startup.connector_directory.clone()))
    // クリップボードの招待リンクは、選択を求めずそのまま接続へ渡す。
    .with_invite_connector(|link| connection::open_invite(&link))
    // 接続先の候補・招待の発行・端末の失効は接続の種類で分けない。
    .with_web_access_control(Arc::new(web_access::HostWebAccess(host.clone())));
    // 更新は install layout を検出できた実行だけ有効にする。開発用 binary では何もしない。
    if let Some(layout) = install::InstallLayout::detect() {
        layout.record();
        let updater = Arc::new(updater::AppUpdater::new(
            layout.root().to_owned(),
            settings_session,
        ));
        let changed = {
            let updater = updater.clone();
            move || updater.settings_changed()
        };
        desktop_services = desktop_services.with_updater(
            sf_app::ui::UpdaterHandle::new(
                updater.clone(),
                updater.watch(),
                updater::CHECK_INTERVAL,
            )
            .with_settings_changed(changed),
        );
    }
    if let Some(connection) = connection_identity {
        desktop_services = desktop_services.with_connection_identity(connection);
    }
    desktop::run(session, desktop_services, initial_view);
}

mod main_helpers;

use main_helpers::{connection_hint, option_index, same_workspace};
