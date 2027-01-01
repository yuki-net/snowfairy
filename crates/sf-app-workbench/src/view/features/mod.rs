//! 本体が持つ Feature のうち、機能 crate へ分けないもの。

pub(crate) mod command_search;
pub(crate) mod conversation;
pub(crate) mod editor;
pub(crate) mod extensions_fixtures;
pub(crate) mod file_tree;
pub(crate) mod keymap;
pub(crate) mod quota;
pub(crate) mod resource_manager;
pub(crate) mod settings;
pub(crate) mod terminal;
pub(crate) use sf_app_shell::runtime::{settings_coordinator, settings_sources};
pub(crate) mod update;
pub(crate) mod v2_panels;

pub(crate) fn localizer(cx: &gpui::App) -> sf_ui_kit::localization::Localizer {
    let mut locale = sf_ui_kit::localization::Localizer::bundled();
    if let Some(coordinator) =
        sf_app_shell::runtime::settings_coordinator::SettingsCoordinator::try_shared(cx)
    {
        let values = coordinator.read(cx).values.clone();
        let _ = locale.set_active(&values.locale());
    }
    locale
}

pub(crate) fn translate(locale: &sf_ui_kit::localization::Localizer, key: &str) -> String {
    locale.resolve(&sf_protocol::localization::MessageId::new(key))
}

pub mod id {
    pub use sf_app_shell::ids::*;
}
