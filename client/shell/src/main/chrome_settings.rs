use super::*;
use protocol_types::extension_ui::{SidebarColumns, TabDisplay};

/// 設定の「レイアウト」ページが読み書きするバーとタブの表示状態。
///
/// 実体は chrome レイアウト（宣言キャッシュ）とウィンドウ状態が持つ。設定ファイルには
/// 置かず、レイアウトのカスタマイズ画面は並べ替えだけを扱う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeSettingsView {
    pub top_bar: bool,
    pub bottom_bar: bool,
    pub panel_controls: bool,
    pub tab_display: TabDisplay,
    pub sidebar_columns: SidebarColumns,
}

/// 設定ページから切り替える 1 項目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeSettingChange {
    TopBar(bool),
    BottomBar(bool),
    PanelControls(bool),
    TabDisplay(TabDisplay),
    SidebarColumns(SidebarColumns),
}

impl Shell {
    /// 設定ページへ出す現在の表示状態。
    pub fn chrome_settings_view(&self) -> ChromeSettingsView {
        ChromeSettingsView {
            top_bar: self.shell.chrome.top_bar_visible(),
            bottom_bar: self.shell.chrome.bottom_bar_visible(),
            panel_controls: self.shell.show_panel_controls,
            tab_display: self.shell.chrome.tab_display(),
            sidebar_columns: self.shell.chrome.sidebar_columns(),
        }
    }

    /// 設定ページからの切り替えを chrome へ反映する。変わらないときは何もしない。
    pub fn apply_chrome_setting(&mut self, change: ChromeSettingChange, cx: &mut Context<Self>) {
        let before = self.chrome_settings_view();
        match change {
            ChromeSettingChange::TopBar(visible) => {
                if before.top_bar != visible {
                    self.shell.chrome.toggle_top_bar();
                }
            }
            ChromeSettingChange::BottomBar(visible) => {
                if before.bottom_bar != visible {
                    self.shell.chrome.toggle_bottom_bar();
                }
            }
            ChromeSettingChange::PanelControls(visible) => {
                self.shell.show_panel_controls = visible;
            }
            ChromeSettingChange::TabDisplay(display) => {
                self.shell.chrome.set_tab_display(display);
            }
            ChromeSettingChange::SidebarColumns(columns) => {
                self.shell.chrome.set_sidebar_columns(columns);
            }
        }
        if self.chrome_settings_view() != before {
            cx.notify();
        }
    }
}
