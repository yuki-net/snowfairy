//! 設定の定義データ。UI はこのデータだけを入力に画面を組み立てる。

use crate::settings::scope::{ScopeKind, SettingsScope};
use crate::settings::value::{SettingOption, SettingValue, ValueKind};

mod pages;
pub use pages::*;

/// 設定キー。定義カタログに存在するキーだけが保存できる。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SettingKey(&'static str);

impl SettingKey {
    pub const fn new(key: &'static str) -> Self {
        Self(key)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

pub const UI_THEME: SettingKey = SettingKey::new("ui.theme");
pub const UI_ACCENT: SettingKey = SettingKey::new("ui.accent");
pub const UI_SYNTAX_THEME: SettingKey = SettingKey::new("ui.syntax-theme");
pub const UI_LOCALE: SettingKey = SettingKey::new("ui.locale");
pub const TERMINAL_FONT_FAMILY: SettingKey = SettingKey::new("terminal.font-family");
pub const TERMINAL_FONT_SIZE: SettingKey = SettingKey::new("terminal.font-size");
pub const TERMINAL_LINE_HEIGHT: SettingKey = SettingKey::new("terminal.line-height-percent");
pub const TERMINAL_CARET_SHAPE: SettingKey = SettingKey::new("terminal.caret-shape");
pub const TERMINAL_DEFAULT_PROFILE: SettingKey = SettingKey::new("terminal.default-profile");
pub const UPDATE_MODE: SettingKey = SettingKey::new("update.mode");
pub const UPDATE_SOURCE: SettingKey = SettingKey::new("update.source");
pub const UPDATE_SOURCE_LOCATION: SettingKey = SettingKey::new("update.source-location");
pub const TABS_CLOSE_ON_SHIFT_CLICK: SettingKey = SettingKey::new("tabs.closeOnShiftClick");
pub const TABS_WRAP_ON_OVERFLOW: SettingKey = SettingKey::new("tabs.wrapOnOverflow");
pub const QUOTA_MODE: SettingKey = SettingKey::new("quota.mode");
pub const QUOTA_SHOW_PERCENT: SettingKey = SettingKey::new("quota.showPercent");
pub const QUOTA_SHOW_TIME_MARKER: SettingKey = SettingKey::new("quota.showTimeMarker");
pub const QUOTA_WIDTH: SettingKey = SettingKey::new("quota.width");
pub const QUOTA_PROVIDER_ANTIGRAVITY_ENABLED: SettingKey =
    SettingKey::new("quota.provider.antigravity.enabled");
pub const QUOTA_PROVIDER_CLAUDE_ENABLED: SettingKey =
    SettingKey::new("quota.provider.claude.enabled");
pub const QUOTA_PROVIDER_OPENCODE_ENABLED: SettingKey =
    SettingKey::new("quota.provider.opencode.enabled");
pub const QUOTA_PROVIDER_MISTRAL_ENABLED: SettingKey =
    SettingKey::new("quota.provider.mistral.enabled");
/// 選択候補の供給元。値そのものではなく、UI が所有する一覧を指す。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionSource {
    /// 定義データが持つ固定候補。
    Values(Vec<SettingOption>),
    /// 登録済みのUIテーマ。
    Themes,
    /// 登録済みのアクセントプリセット。
    Accents,
    /// 対応ロケール。
    Locales,
    /// 機能が登録した供給元（[`crate::settings::source::SettingsSourceProvider`]）から取る。
    ///
    /// 候補や既定値が Host の公開情報など実行時の状態に依存する設定は、
    /// その機能が供給者として登録する。定義データは供給元の型を知らない。
    Provided,
}

/// 項目の表示形式。候補の数ではなく、この宣言でコントロールが決まる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingControl {
    /// 候補から選ぶ。開いたパネルで選ばせる。
    Choice(OptionSource),
    /// 真偽を切り替えるチェックボックス。
    Toggle,
    /// 値を直接入力する欄。数値は数値として保存する。
    Input,
    /// 範囲つきの数値スライダー。
    Range { min: i64, max: i64, step: i64 },
}

/// 1つの設定項目の定義。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingDefinition {
    pub key: SettingKey,
    /// 項目を表示するページID。
    pub page: &'static str,
    /// ページ内の節の表示名。節を持たない項目は `None`。
    pub section: Option<&'static str>,
    /// 行の見出しに添えるブランド印（例: クォータのプロバイダー）。
    pub mark: Option<&'static str>,
    /// 表示名の翻訳キー。
    pub label: &'static str,
    /// 補足説明の翻訳キー。
    pub description: Option<&'static str>,
    pub control: SettingControl,
    pub value_kind: ValueKind,
    /// どのスコープまで保存を許すか。定義が無いスコープは保存できない。
    pub scopes: &'static [ScopeKind],
    /// どこにも保存されていないときの値。
    pub default: Option<SettingValue>,
}

impl SettingDefinition {
    pub fn accepts(&self, value: &SettingValue) -> bool {
        if value.kind() != self.value_kind {
            return false;
        }
        match &self.control {
            SettingControl::Choice(OptionSource::Values(options)) => {
                options.iter().any(|option| &option.value == value)
            }
            SettingControl::Choice(_) => true,
            SettingControl::Toggle => matches!(value, SettingValue::Flag(_)),
            SettingControl::Input => match value {
                SettingValue::Text(text) => !text.trim().is_empty(),
                SettingValue::Integer(_) => true,
                SettingValue::Flag(_) => false,
            },
            SettingControl::Range { min, max, step } => match value {
                SettingValue::Integer(value) => {
                    *value >= *min && *value <= *max && (*step <= 0 || (*value - *min) % *step == 0)
                }
                _ => false,
            },
        }
    }

    pub fn allows_scope(&self, scope: &SettingsScope) -> bool {
        self.scopes.contains(&scope.kind())
    }
}

/// 設定ナビの1行。子を持てば折りたためる見出し、持たなければページを開く葉になる。
///
/// 子も同じ型を取るため入れ子の深さに制限はない。アイコンを持てるのは見出し行だけで、
/// 葉はページを指すだけなのでアイコンを持てない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingNode {
    /// この行の直前に区切り線を引く。
    pub separator_before: bool,
    pub kind: SettingNodeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingNodeKind {
    /// 子を持つ見出し行。選ぶと子の先頭ページを開く。
    Branch {
        id: &'static str,
        /// 表示名の翻訳キー。
        label: &'static str,
        /// 設定ナビのアイコン名。UI が自前のアイコンカタログで解決する。
        icon: &'static str,
        children: &'static [SettingNode],
    },
    /// 設定ページを開く葉行。表示名はページの定義から取る。
    Page { page: &'static str },
}

impl SettingNode {
    /// ページを開く葉行。見出し行と同じ形で宣言できるようにする。
    pub const fn leaf(page: &'static str) -> Self {
        Self {
            separator_before: false,
            kind: SettingNodeKind::Page { page },
        }
    }

    /// 見出し行のID。葉行は開閉しないため持たない。
    pub fn branch_id(&self) -> Option<&'static str> {
        match self.kind {
            SettingNodeKind::Branch { id, .. } => Some(id),
            SettingNodeKind::Page { .. } => None,
        }
    }

    /// 見出し行の表示名の翻訳キー。
    pub fn label(&self) -> Option<&'static str> {
        match self.kind {
            SettingNodeKind::Branch { label, .. } => Some(label),
            SettingNodeKind::Page { .. } => None,
        }
    }
}
