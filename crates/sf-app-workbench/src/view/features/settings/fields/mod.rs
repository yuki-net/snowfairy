use super::*;
use crate::view::features::settings_coordinator::Change;
use gpui::{Context, Focusable, Window};
use sf_protocol::settings::{
    Label, OptionSource, SettingControl, SettingDefinition, SettingKey, SettingOption,
    SettingValue, ValueKind,
};
use sf_ui_kit::components::form;
use sf_ui_kit::{theme, tokens};

pub(in crate::view::features::settings) struct ExtensionTextEdit {
    pub(in crate::view::features::settings) key: String,
    pub(in crate::view::features::settings) kind: sf_protocol::settings::ValueKind,
    pub(in crate::view::features::settings) input:
        gpui::Entity<crate::view::components::SearchInput>,
    pub(in crate::view::features::settings) draft: String,
    pub(in crate::view::features::settings) _subscription: gpui::Subscription,
}

/// 単一行の値編集。IME 対応は共通の入力部品に任せる。
pub(in crate::view::features::settings) struct TextEdit {
    pub(in crate::view::features::settings) key: SettingKey,
    pub(in crate::view::features::settings) input:
        gpui::Entity<crate::view::components::SearchInput>,
    /// 入力中の値。確定するまで保存しない。
    pub(in crate::view::features::settings) draft: String,
    pub(in crate::view::features::settings) _subscription: gpui::Subscription,
}

mod effective_values;
mod field_rows;
