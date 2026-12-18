//! Desktop の起動時に一度だけ行う初期化（診断ログと App Global）。

#[cfg(not(target_family = "wasm"))]
use gpui::App;

/// 診断ログの tracing subscriber を初期化する。Debug は Console 用 store へも流し、
/// Release でも保存失敗などのエラーを stderr に残す。
#[cfg(not(target_family = "wasm"))]
pub fn init_tracing() {
    use tracing_subscriber::Layer;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_filter(tracing_subscriber::filter::LevelFilter::INFO);
    let registry = tracing_subscriber::registry().with(stderr_layer);
    // set_global_default は 2 回目で panic するため try_init を使う。
    #[cfg(debug_assertions)]
    let _ = registry
        .with(crate::view::devtools::console::diagnostic_layer())
        .try_init();
    #[cfg(not(debug_assertions))]
    let _ = registry.try_init();
}

/// Desktop UI がイベントループ開始時に必要とする App Global と Keymap を初期化する。
#[cfg(not(target_family = "wasm"))]
pub fn initialize(cx: &mut App, services: &crate::view::DesktopServices) {
    let settings = services.settings.settings();
    sf_ui_kit::theme::init(
        &sf_protocol::extension_ui::ThemeId::new(settings.theme().to_owned()),
        settings.syntax_theme(),
        cx,
    );
    crate::view::features::settings_coordinator::SettingsCoordinator::init(
        services.settings.clone(),
        cx,
    );
    #[cfg(all(feature = "hot-reload", debug_assertions))]
    super::hot_reload::init(cx);
    crate::view::keymap::gpui::bind_keys(cx);
    cx.set_global(sf_app_shell::ShortcutLabels(Some(
        crate::view::app::shortcut_label,
    )));
    #[cfg(debug_assertions)]
    crate::view::devtools::init(cx);
    #[cfg(all(debug_assertions, not(target_family = "wasm")))]
    cx.set_global(sf_app_shell::DevtoolsToggle(Some(
        crate::view::devtools::toggle_devtool,
    )));
}
