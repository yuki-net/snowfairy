use super::*;
use sf_ui_kit::components::{IconName, Menu, MenuEntry, MenuItemSpec};

impl Shell {
    pub(in crate::view::main) fn open_chrome_context_menu(
        &mut self,
        surface: ChromeSurface,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.chrome_context_menu = Some((surface, position));
        self.shell.header_menu_open = false;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        self.shell.tool_picker = None;
        self.tab_context = None;
        self.custom_shortcut_picker = None;
        self.branch_open = false;
        cx.notify();
    }

    pub(in crate::view::main) fn close_chrome_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.chrome_context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(in crate::view::main) fn render_chrome_context_menu(
        &self,
        surface: ChromeSurface,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let click = cx.listener(move |this, _, _, cx| {
            this.open_chrome_customizer(surface, cx);
        });
        let entry = MenuEntry::new_with_icon_slot(
            MenuItemSpec {
                id: "toolbar-customize".into(),
                label: self.t("chrome.customize.menu-item").into(),
                icon: Some(IconName::Settings2),
                ..MenuItemSpec::default()
            },
            true,
            cx,
            move |row| {
                row.debug_selector(|| "chrome-context-customize".into())
                    .on_click(click)
                    .into_any_element()
            },
        );
        let menu = Menu::new("chrome-context-menu-column", vec![entry])
            .padding(tokens::spacing::SM)
            .debug_selector("chrome-context-menu");
        sf_ui_kit::components::floating_tree(anchor, point(px(0.0), px(0.0))).child(
            div()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.close_chrome_context_menu(cx);
                }))
                .child(menu),
        )
    }
}
