//! 設定の Scope / Owner 分離モデル。保存形式・定義データ・共有 state の契約を提供する。
//!
//! - どの設定をどの所有者（User / Host / Project）が持てるかは [`definition`] の定義データが決める。
//! - 保存は所有者ごとの [`crate::settings::document::SettingsRepository`] が担う。
//! - UI は解決済みの設定値（`sf-app-shell` クレートの `ResolvedSettings`）だけを読み、[`state::SettingsModel`] の購読で更新を受け取る。

pub mod catalog;
pub mod definition;
pub mod document;
pub mod error;
pub mod extension;
pub mod scope;
pub mod source;
pub mod syntax;
pub mod update;
pub mod value;

pub use crate::settings::document::{
    DOCUMENT_VERSION, LEGACY_DOCUMENT_VERSION, LegacyGlobalSettings, SettingsDocument,
    SettingsRepository,
};
pub use catalog::catalog;
pub use definition::{
    DefinitionCatalog, FeaturePage, OptionSource, PageAction, PageAvailability, PageProvider,
    QUOTA_MODE, QUOTA_PROVIDER_ANTIGRAVITY_ENABLED, QUOTA_PROVIDER_CLAUDE_ENABLED,
    QUOTA_PROVIDER_MISTRAL_ENABLED, QUOTA_PROVIDER_OPENCODE_ENABLED, QUOTA_SHOW_PERCENT,
    QUOTA_SHOW_TIME_MARKER, QUOTA_WIDTH, SettingControl, SettingDefinition, SettingKey,
    SettingNode, SettingNodeKind, SettingPage, SettingPageContent, TABS_CLOSE_ON_SHIFT_CLICK,
    TABS_WRAP_ON_OVERFLOW, TERMINAL_CARET_SHAPE, TERMINAL_DEFAULT_PROFILE, TERMINAL_FONT_FAMILY,
    TERMINAL_FONT_SIZE, TERMINAL_LINE_HEIGHT, UI_ACCENT, UI_LOCALE, UI_SYNTAX_THEME, UI_THEME,
    UPDATE_MODE, UPDATE_SOURCE, UPDATE_SOURCE_LOCATION,
};
pub use error::SettingsError;
pub use extension::{ExtensionSettingDefinition, ExtensionSettingsCatalog};
pub use scope::{HostId, ProjectId, ScopeKind, SettingsContext, SettingsScope};
pub use source::SettingsSourceProvider;
pub use syntax::{SyntaxTheme, TerminalCaretShape};
pub use update::{UpdateMode, UpdateSource};
pub use value::{Label, SettingOption, SettingValue, ValueKind};

/// 既存の利用側が使う既定ロケール。定義データの既定値と一致させる。
pub const DEFAULT_LOCALE: &str = "en-US";

/// 既定のテーマ id。
pub const DEFAULT_THEME: &str = "snowfairy.dark";
/// 既定のアクセント id。
pub const DEFAULT_ACCENT: &str = "main";
