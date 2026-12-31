use super::*;
use sf_ui_kit::components::{Menu, MenuEntry, MenuItemSpec};

const PANEL_MENU: &[(&str, &str, &str)] = &[
    ("context.add-panel-right", "context.add-panel-right", "add"),
    ("context.add-panel-below", "context.add-panel-below", "add"),
    (
        "context.fullscreen-panel",
        "context.fullscreen-panel",
        "fullscreen",
    ),
    ("context.hide-panel", "context.hide-panel", "visibility"),
    ("context.close-panel", "context.close-panel", "close"),
];

impl Shell {
    pub(super) fn open_panel_context(
        &mut self,
        panel_id: PanelId,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.shell.layout.panel(&panel_id).is_none() {
            return;
        }
        self.panel_context = Some((panel_id, anchor));
        self.tab_context = None;
        self.chrome_context_menu = None;
        self.shell.header_menu_open = false;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        self.shell.tool_picker = None;
        cx.notify();
    }

    pub(super) fn close_panel_context(&mut self, cx: &mut Context<Self>) {
        if self.panel_context.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn render_panel_context(
        &self,
        (panel_id, anchor): (PanelId, Point<Pixels>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(_panel) = self.shell.layout.panel(&panel_id) else {
            return div().into_any_element();
        };
        let zone = self
            .shell
            .layout
            .zone_for_panel(&panel_id)
            .unwrap_or(ZonePosition::Main);
        let enabled = |action: &str| match action {
            "add" => false,
            "fullscreen" => true,
            "visibility" => zone != ZonePosition::Main,
            "close" => true,
            _ => false,
        };
        let mut entries = Vec::new();
        for (id, label, action) in PANEL_MENU {
            let action_id = (*action).to_owned();
            let id = *id;
            let item_enabled = enabled(action);
            let panel_id = panel_id.clone();
            let zone = zone;
            let click = cx.listener(move |this, _, _, cx| {
                this.panel_context = None;
                match action_id.as_str() {
                    "fullscreen" => {
                        this.cinema_panel = Some(panel_id.clone());
                    }
                    "visibility" => {
                        this.toggle_panel_visibility(panel_id.clone(), cx);
                    }
                    "close" => {
                        if let Some(panel) = this.shell.layout.panel(&panel_id) {
                            let tabs = panel.tabs.clone();
                            if !tabs.is_empty() {
                                cx.emit(UiCommand::CloseTabs(tabs));
                            }
                        }
                    }
                    "add" => {
                        let _ = zone;
                    }
                    _ => {}
                }
                cx.notify();
            });
            let spec = MenuItemSpec {
                id: id.into(),
                label: self.t(label).into(),
                enabled: item_enabled,
                separator_before: *action != "add"
                    && (*action == "fullscreen" || *action == "visibility" || *action == "close"),
                ..MenuItemSpec::default()
            };
            entries.push(MenuEntry::new_with_icon_slot(spec, false, cx, move |row| {
                row.debug_selector(move || id.into())
                    .when(item_enabled, |row| row.on_click(click))
                    .into_any_element()
            }));
        }
        let menu = Menu::new("panel-context-menu", entries)
            .padding(tokens::spacing::SM)
            .debug_selector("panel-context-menu");
        sf_ui_kit::components::floating_tree(anchor, point(px(0.0), px(0.0)))
            .child(
                div()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.close_panel_context(cx);
                    }))
                    .child(menu),
            )
            .into_any_element()
    }
}
