//! パネル外 UI（バー・ボタン・メニュー・コマンド）の宣言語彙。
//!
//! 宣言は提供元（コア機能・拡張）が持ち、表示位置や表示状態は利用者データ
//! [`ChromeLayout`] が持つ。両者を分けることで、後から配置編集を足しても
//! 宣言スキーマを作り直さずに済む。

use serde::{Deserialize, Serialize};

use crate::extension_ui::{CommandId, IconId};
use crate::localization::MessageId;

mod declarations;
pub use declarations::{ChromeItemDeclaration, CommandDeclaration, CustomShortcut};

mod layout;
pub use layout::ChromeLayout;

/// パネル外の面。上下左右はそれぞれ独立したバーとして扱う。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChromeSurface {
    TopBar,
    BottomBar,
    LeftBar,
    RightBar,
}

impl ChromeSurface {
    pub const ALL: [Self; 4] = [Self::TopBar, Self::BottomBar, Self::LeftBar, Self::RightBar];

    pub const fn id(self) -> &'static str {
        match self {
            Self::TopBar => "top-bar",
            Self::BottomBar => "bottom-bar",
            Self::LeftBar => "left-bar",
            Self::RightBar => "right-bar",
        }
    }

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::TopBar => "chrome.surface.top",
            Self::BottomBar => "chrome.surface.bottom",
            Self::LeftBar => "chrome.surface.left",
            Self::RightBar => "chrome.surface.right",
        }
    }
}

/// バー内の配置領域。左右の並びは End が右端になる。
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum ChromeRegion {
    #[default]
    Start,
    Center,
    End,
}

impl ChromeRegion {
    pub const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];
}

/// バー項目を出す条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChromeItemVisibility {
    #[default]
    Always,
    /// ヘッダーのパネル開閉ボタン群と同じ表示設定に従う。
    PanelControls,
}

/// コマンドではない下部バー等のウィジェット。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChromeWidget {
    Breadcrumb,
    Status,
    CursorPosition,
    LineEnding,
    Encoding,
    Quota,
}

impl ChromeWidget {
    pub const ALL: [Self; 6] = [
        Self::Breadcrumb,
        Self::Status,
        Self::CursorPosition,
        Self::LineEnding,
        Self::Encoding,
        Self::Quota,
    ];

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Breadcrumb => "chrome.widget.breadcrumb",
            Self::Status => "chrome.widget.status",
            Self::CursorPosition => "chrome.widget.cursor-position",
            Self::LineEnding => "chrome.widget.line-ending",
            Self::Encoding => "chrome.widget.encoding",
            Self::Quota => "chrome.widget.quota",
        }
    }
}

/// バー項目の供給元。コマンド・組み込みウィジェット・利用者作成ショートカット。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChromeSlotSource {
    Command(CommandId),
    Widget(ChromeWidget),
    /// 利用者が作成したカスタムショートカット。ID は [`CustomShortcut`] を参照する。
    Custom(String),
}

impl ChromeSlotSource {
    pub fn kind(&self) -> ChromeSlotSourceKind {
        match self {
            Self::Command(_) => ChromeSlotSourceKind::Command,
            Self::Widget(_) => ChromeSlotSourceKind::Widget,
            Self::Custom(_) => ChromeSlotSourceKind::Custom,
        }
    }

    pub fn command(&self) -> Option<&CommandId> {
        match self {
            Self::Command(command) => Some(command),
            Self::Widget(_) | Self::Custom(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeSlotSourceKind {
    Command,
    Widget,
    Custom,
}

/// タブの表示形式。`Default` はメイン・下バーをアイコン＋テキスト、
/// 左右サイドバーをアイコンのみにする。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabDisplay {
    #[default]
    Default,
    Text,
    Icon,
    Both,
}

impl TabDisplay {
    pub const ALL: [Self; 4] = [Self::Default, Self::Text, Self::Icon, Self::Both];

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Default => "chrome.tab-display.default",
            Self::Text => "chrome.tab-display.text",
            Self::Icon => "chrome.tab-display.icon",
            Self::Both => "chrome.tab-display.both",
        }
    }

    pub const fn shows_icon(self) -> bool {
        matches!(self, Self::Default | Self::Icon | Self::Both)
    }

    pub const fn shows_label(self, _sidebar: bool) -> bool {
        match self {
            Self::Default | Self::Text | Self::Both => true,
            Self::Icon => false,
        }
    }
}

/// 左右サイドバーのタブ列数。2 列は固定幅のアイコングリッドにする。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SidebarColumns {
    #[default]
    One,
    Two,
}

impl SidebarColumns {
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::One => "chrome.sidebar.one-column",
            Self::Two => "chrome.sidebar.two-columns",
        }
    }
}

/// 1 項目の利用者配置。宣言に無い ID は描画時に無視する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChromeSlotPlacement {
    pub id: String,
    pub surface: ChromeSurface,
    pub region: ChromeRegion,
    pub order: i32,
    #[serde(default)]
    pub hidden: bool,
}

/// ドロップダウンメニューの宣言。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuDeclaration {
    pub id: String,
    pub label: MessageId,
    pub icon: IconId,
    pub order: i32,
}

/// メニュー項目。コマンド参照が無い項目は無効項目として表示する。
///
/// パネル外のドロップダウンと、パネル内の右クリックメニュー
/// （[`super::PanelMenu`]）が同じ型を使う。`visibility` / `enabled` は
/// [`super::MenuContext`] の現在値で評価する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuItemDeclaration {
    pub id: String,
    pub menu: String,
    pub label: MessageId,
    #[serde(default)]
    pub command: Option<CommandId>,
    pub order: i32,
    #[serde(default)]
    pub separator_before: bool,
    /// Keymap に Binding が無い場合の表示専用ショートカット。
    #[serde(default)]
    pub shortcut_hint: Option<String>,
    /// 項目のアイコン。パネル内メニューの動的項目などで使う。
    #[serde(default)]
    pub icon: Option<IconId>,
    /// 行の字下げ段数。動的な階層項目の表示に使う。
    #[serde(default)]
    pub indent: u32,
    /// 選択中として強調するか。
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub visibility: super::MenuCondition,
    #[serde(default)]
    pub enabled: super::MenuCondition,
}

#[cfg(test)]
mod tests;
