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

const CHROME_MENU_ITEMS: [(ChromeMenuAction, &str, &str); 3] = [
    (
        ChromeMenuAction::Customize,
        "chrome.menu.customize",
        "chrome-menu-customize",
    ),
    (
        ChromeMenuAction::CycleTabDisplay,
        "menu.view.tab-display",
        "chrome-menu-tab-display",
    ),
    (
        ChromeMenuAction::CycleSidebarColumns,
        "menu.view.sidebar-columns",
        "chrome-menu-sidebar-columns",
    ),
];

impl Shell {
    /// バー・パネル・レールの右クリックから、面の操作メニューを開く。
    pub(super) fn open_chrome_menu(
        &mut self,
        surface: ChromeSurface,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.chrome_menu = Some((surface, anchor));
        self.customize_open = false;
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
            .map(|(action, label, debug_id)| {
                let action = *action;
                let debug_id = *debug_id;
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
                    separator_before: false,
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
