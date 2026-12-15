//! スコープをまたいだ実効値の解決。

use std::collections::BTreeMap;

use sf_protocol::localization::LocaleId;

use sf_protocol::settings::definition::{
    DefinitionCatalog, SettingKey, TERMINAL_CARET_SHAPE, TERMINAL_DEFAULT_PROFILE,
    TERMINAL_FONT_FAMILY, TERMINAL_FONT_SIZE, TERMINAL_LINE_HEIGHT, UI_LOCALE, UI_SYNTAX_THEME,
    UI_THEME, UPDATE_MODE, UPDATE_SOURCE, UPDATE_SOURCE_LOCATION,
};
use sf_protocol::settings::document::SettingsDocument;
use sf_protocol::settings::scope::{SettingsContext, SettingsScope};
use sf_protocol::settings::syntax::{SyntaxTheme, TerminalCaretShape};
use sf_protocol::settings::update::{UpdateMode, UpdateSource};
use sf_protocol::settings::value::SettingValue;

/// 1項目の解決結果。値が無い場合は `value` も `origin` も空になる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSetting {
    value: Option<SettingValue>,
    origin: Option<SettingsScope>,
}

impl ResolvedSetting {
    pub fn value(&self) -> Option<&SettingValue> {
        self.value.as_ref()
    }

    /// 値を保存しているスコープ。既定値のときは `None`。
    pub fn origin(&self) -> Option<&SettingsScope> {
        self.origin.as_ref()
    }
}

/// コンテキストに対する実効値一式。UI はこの型だけを読む。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSettings {
    context: SettingsContext,
    settings: BTreeMap<SettingKey, ResolvedSetting>,
    extension_settings: BTreeMap<String, ResolvedSetting>,
}

include!("resolved_settings.rs");
