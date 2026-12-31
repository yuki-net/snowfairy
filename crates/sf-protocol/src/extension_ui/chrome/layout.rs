use super::*;

/// 利用者が所有する配置データ。宣言とは別に保存する。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromeLayout {
    pub top_bar: bool,
    pub bottom_bar: bool,
    /// フッターだけ高さを可変にする。上・左・右は固定。
    pub bottom_bar_height: f32,
    /// 全バーのタブ表示形式。`Default` は Fleet 型の面ごとの既定を使う。
    pub tab_display: TabDisplay,
    /// 左右サイドバーのタブ列数。
    pub sidebar_columns: SidebarColumns,
    /// 左ツールバーの列数。0 で非表示。
    pub left_toolbar_columns: u8,
    /// 右ツールバーの列数。0 で非表示。
    pub right_toolbar_columns: u8,
    /// 配置の実体。空の間は宣言の推奨位置をそのまま使う。
    /// 一度でも編集すると全項目を実体化し、並び順をここで所有する。
    pub slots: Vec<ChromeSlotPlacement>,
    /// 利用者が作成したショートカット。
    pub custom_shortcuts: Vec<CustomShortcut>,
    /// Stage 1A の上バー順。読み込み時だけ使い、保存は `slots` へ一本化する。
    #[serde(default, rename = "top_items", skip_serializing)]
    pub legacy_top_items: Vec<CommandId>,
}

impl Default for ChromeLayout {
    fn default() -> Self {
        Self {
            top_bar: true,
            bottom_bar: true,
            bottom_bar_height: 31.0,
            // 既存のファイルアイコンを維持し、ツールタブにもアイコンを出す。
            tab_display: TabDisplay::Default,
            sidebar_columns: SidebarColumns::One,
            left_toolbar_columns: 0,
            right_toolbar_columns: 0,
            slots: Vec::new(),
            custom_shortcuts: Vec::new(),
            legacy_top_items: Vec::new(),
        }
    }
}

impl ChromeLayout {
    pub const MIN_BOTTOM_BAR_HEIGHT: f32 = 20.0;
    pub const MAX_BOTTOM_BAR_HEIGHT: f32 = 120.0;

    /// 保存値の範囲外・重複を読み込み時に正規化する。
    pub fn normalized(mut self) -> Self {
        let height = if self.bottom_bar_height.is_finite() {
            self.bottom_bar_height
        } else {
            Self::default().bottom_bar_height
        };
        self.bottom_bar_height =
            height.clamp(Self::MIN_BOTTOM_BAR_HEIGHT, Self::MAX_BOTTOM_BAR_HEIGHT);
        self.left_toolbar_columns = self.left_toolbar_columns.min(2);
        self.right_toolbar_columns = self.right_toolbar_columns.min(2);
        let mut seen = std::collections::HashSet::new();
        self.slots.retain(|slot| !slot.id.is_empty());
        self.slots.retain(|slot| seen.insert(slot.id.clone()));
        self.custom_shortcuts.retain(|shortcut| {
            !shortcut.id.is_empty()
                && !shortcut.label.as_str().is_empty()
                && !shortcut.command.as_str().is_empty()
                && !shortcut.icon.as_str().is_empty()
        });
        let mut custom_ids = std::collections::HashSet::new();
        self.custom_shortcuts
            .retain(|shortcut| custom_ids.insert(shortcut.id.clone()));
        let mut legacy_ids = std::collections::HashSet::new();
        self.legacy_top_items
            .retain(|command| legacy_ids.insert(command.clone()));
        self
    }

    pub fn toggle_top_bar(&mut self) -> bool {
        self.top_bar = !self.top_bar;
        self.top_bar
    }

    pub fn toggle_bottom_bar(&mut self) -> bool {
        self.bottom_bar = !self.bottom_bar;
        self.bottom_bar
    }

    pub fn custom_shortcut(&self, id: &str) -> Option<&CustomShortcut> {
        self.custom_shortcuts
            .iter()
            .find(|shortcut| shortcut.id == id)
    }
}
