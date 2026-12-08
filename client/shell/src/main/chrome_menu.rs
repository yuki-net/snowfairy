use super::*;
use client_ui_kit::components::{Menu, MenuEntry, MenuItemSpec};
use protocol_types::extension_ui::ChromeSurface;

/// バーやパネルの外側を右クリックしたときの項目。カスタマイズ画面はこの中の 1 つから開く。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChromeMenuAction {
    Customize,
    CycleTabDisplay,
    CycleSidebarColumns,
}

/// 並びは「カスタマイズ / 見た目の切り替え」の 2 組に分ける。4 つ目は区切り線を前置するか。
/// 見た目の切り替えは右クリックだけで完結させ、カスタマイズだけタブを開く。
const CHROME_MENU_ITEMS: [(ChromeMenuAction, &str, &str, bool); 3] = [
    (
        ChromeMenuAction::Customize,
        "view.customize",
        "chrome-menu-customize",
        false,
    ),
    (
        ChromeMenuAction::CycleTabDisplay,
        "menu.view.tab-display",
        "chrome-menu-tab-display",
        true,
    ),
    (
        ChromeMenuAction::CycleSidebarColumns,
        "menu.view.sidebar-columns",
        "chrome-menu-sidebar-columns",
        false,
    ),
];

/// 面の右クリックを面の操作メニューへ繋ぐ。ヘッダー・フッター・パネルのタブ列・
/// 外側レールのどれもこの 1 か所だけを使い、右クリックで直接カスタマイズを開かない。
pub(super) fn chrome_menu_handler(
    surface: ChromeSurface,
    cx: &Context<Shell>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
        this.open_chrome_menu(surface, event.position, cx);
    })
}

impl Shell {
    /// バー・パネル・レールの右クリックから、面の操作メニューを開く。
    pub(super) fn open_chrome_menu(
        &mut self,
        surface: ChromeSurface,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.chrome_menu = Some((surface, anchor));
        self.shell.header_menu_open = false;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        cx.notify();
    }

    pub(super) fn render_chrome_menu(
        &self,
        (surface, anchor): (ChromeSurface, Point<Pixels>),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entries = CHROME_MENU_ITEMS
            .iter()
            .map(|(action, label, debug_id, separator_before)| {
                let action = *action;
                let debug_id = *debug_id;
                let separator_before = *separator_before;
                let spec = MenuItemSpec {
                    id: debug_id.into(),
                    label: self.t(label).into(),
                    shortcut: None,
                    icon: None,
                    enabled: true,
                    selected: false,
                    indent: 0,
                    tree: None,
                    submenu: false,
                    separator_before,
                };
                MenuEntry::new(spec, cx, |row| {
                    row.debug_selector(move || debug_id.into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.chrome_menu = None;
                            match action {
                                ChromeMenuAction::Customize => {
                                    this.open_chrome_customizer(surface, cx);
                                }
                                ChromeMenuAction::CycleTabDisplay => {
                                    this.shell.chrome.cycle_tab_display();
                                }
                                ChromeMenuAction::CycleSidebarColumns => {
                                    this.shell.chrome.toggle_sidebar_columns();
                                }
                            }
                            cx.notify();
                        }))
                        .into_any_element()
                })
            })
            .collect();
        client_ui_kit::components::floating_tree(anchor, point(px(0.), px(0.))).child(
            div()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.chrome_menu = None;
                    cx.notify();
                }))
                .child(
                    Menu::new("chrome-context-menu", entries).debug_selector("chrome-context-menu"),
                ),
        )
    }
}
