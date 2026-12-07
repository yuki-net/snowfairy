use serde::{Deserialize, Serialize};

/// 左右パネルの外側に置くタブ列（レール）の列数。パネル内のタブ列とは別に持つ。
///
/// `None` は Fleet 型で、タブはパネル内のヘッダーに並ぶ。`One` / `Two` はタブを
/// パネルの外側のレールへ移し、アイコンだけを縦（2 列時は列優先）に並べる。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SidebarColumns {
    #[default]
    None,
    One,
    Two,
}

impl SidebarColumns {
    pub const ALL: [Self; 3] = [Self::None, Self::One, Self::Two];

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::None => "chrome.sidebar.none",
            Self::One => "chrome.sidebar.one-column",
            Self::Two => "chrome.sidebar.two-columns",
        }
    }

    /// レールの列数。0 のときはレールを出さない。
    pub const fn count(self) -> usize {
        match self {
            Self::None => 0,
            Self::One => 1,
            Self::Two => 2,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::None => Self::One,
            Self::One => Self::Two,
            Self::Two => Self::None,
        }
    }
}
