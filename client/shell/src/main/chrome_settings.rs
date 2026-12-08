use super::*;
use protocol_types::extension_ui::SidebarColumns;

/// 設定の「レイアウト」ページが読み書きするバーとレールの表示状態。
///
/// 実体は chrome レイアウト（宣言キャッシュに保存）とウィンドウ状態が持つ。設定ファイルには
/// 置かず、レイアウトのカスタマイズ画面は並べ替えだけを扱う。左右のレールは連動しない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeSettingsView {
    pub left_rail: SidebarColumns,
    pub right_rail: SidebarColumns,
    pub bottom_bar: bool,
    pub panel_controls: bool,
}

/// 設定ページから切り替える 1 項目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeSettingChange {
    LeftRail(SidebarColumns),
    RightRail(SidebarColumns),
    BottomBar(bool),
    PanelControls(bool),
}

impl Shell {
    /// 設定ページへ出す現在の表示状態。
    pub fn chrome_settings_view(&self) -> ChromeSettingsView {
        ChromeSettingsView {
            left_rail: self.shell.chrome.left_rail(),
            right_rail: self.shell.chrome.right_rail(),
            bottom_bar: self.shell.chrome.bottom_bar_visible(),
            panel_controls: self.shell.show_panel_controls,
        }
    }

    /// 設定ページからの切り替えを chrome へ反映する。変わらないときは何もしない。
    pub fn apply_chrome_setting(&mut self, change: ChromeSettingChange, cx: &mut Context<Self>) {
        let before = self.chrome_settings_view();
        match change {
            ChromeSettingChange::LeftRail(columns) => {
                self.shell.chrome.set_left_rail(columns);
            }
            ChromeSettingChange::RightRail(columns) => {
                self.shell.chrome.set_right_rail(columns);
            }
            ChromeSettingChange::BottomBar(visible) => {
                if before.bottom_bar != visible {
                    self.shell.chrome.toggle_bottom_bar();
                }
            }
            ChromeSettingChange::PanelControls(visible) => {
                self.shell.show_panel_controls = visible;
            }
        }
        if self.chrome_settings_view() != before {
            cx.notify();
        }
    }
}
