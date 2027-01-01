use super::*;
use sf_protocol::extension_ui::ChromeRegion;
use sf_ui_kit::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, Menu, MenuEntry, MenuItemSpec, Popup,
    PopupPlacement, PopupScope, button_with,
};

impl Shell {
    pub(super) fn render_header_center(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w(px(0.0))
            .min_w(px(0.0))
            .px(tokens::spacing::GAP)
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(self.render_workspace_widget(window, cx))
            .child(self.render_top_bar_region(ChromeRegion::Center, window, cx))
            .when_some(self.header_panels.clone(), |header, picker| {
                header.child(picker)
            })
    }

    fn render_workspace_widget(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let workspace_open = self.shell.workspace_menu_open;
        let branch_open = self.branch_open;
        let active = workspace_open || branch_open;
        let mut options = ButtonOptions::new(ButtonSize::Md);
        options.variant = ButtonVariant::Bare;
        let trigger = button_with(
            "header-workspace",
            sf_app_core::state::short_workspace_label(
                Some(self.session.workspace_name()),
                self.session.workspace_id.as_deref(),
            ),
            options,
            cx,
        )
        .debug_selector(|| "workspace-menu-trigger".into())
        .on_click(cx.listener(|this, _, window, cx| {
            this.toggle_header_popup(super::HeaderPopup::Workspace, cx);
            if this.shell.workspace_menu_open {
                sf_ui_kit::gpui_compat::focus(window, &this.focus_handle, cx);
            }
        }));
        let popup = Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
            .offset_y(px(6.0))
            .on_dismiss(cx.listener(|this, _: &(), _, cx| this.close_workspace_menu(cx)))
            .when(workspace_open, |popup| {
                popup.content(self.render_workspace_menu(window, cx))
            });
        div()
            .flex()
            .min_w(px(0.0))
            .items_center()
            .gap(tokens::spacing::XS)
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(gpui::rgba(0x00000000))
            .px(px(2.0))
            .text_size(tokens::typography::FONT_SM)
            .when(active, |pill| pill.bg(colors.surface_selected))
            .when(!active, |pill| {
                pill.hover(move |style| style.bg(colors.surface_hover))
            })
            .child(popup)
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(px(12.0))
                    .color(colors.text_secondary),
            )
            .child(self.render_branch_picker(window, cx))
    }

    fn close_workspace_menu(&mut self, cx: &mut Context<Self>) {
        if self.shell.workspace_menu_open {
            self.shell.workspace_menu_open = false;
            cx.notify();
        }
    }

    pub fn workspace_menu_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shell.workspace_menu_open && event.keystroke.key == "escape" {
            self.close_workspace_menu(cx);
        }
    }

    fn render_workspace_menu(&self, window: &Window, cx: &mut Context<Self>) -> Menu {
        let spec = |id: String, label: String, icon, enabled, separator_before| MenuItemSpec {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            icon,
            enabled,
            selected: false,
            indent: 0,
            tree: None,
            submenu: false,
            separator_before,
            ..MenuItemSpec::default()
        };
        let open = spec(
            "workspace-open".into(),
            "開く…".into(),
            Some(IconName::Files),
            true,
            false,
        );
        let mut entries = Vec::new();
        if let Some(connection) = self
            .session
            .connection
            .as_ref()
            .filter(|connection| connection.can_switch)
        {
            let heading = spec(
                "workspace-switch-title".into(),
                "Workspace を切り替え".into(),
                Some(IconName::Plug),
                false,
                true,
            );
            entries.push(MenuEntry::new(heading, cx, |row| row.into_any_element()));
            for (index, workspace) in connection.workspaces.iter().enumerate() {
                let current = self.session.workspace_id.as_deref() == Some(workspace.id.as_str());
                let mut item = spec(
                    format!("workspace-switch-{index}"),
                    workspace.name.clone(),
                    Some(IconName::Plug),
                    !current,
                    false,
                );
                item.selected = current;
                let id = workspace.id.clone();
                entries.push(MenuEntry::new(item, cx, |row| {
                    let id = id.clone();
                    row.debug_selector(move || format!("workspace-menu-switch-{index}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.close_workspace_menu(cx);
                            cx.emit(UiCommand::SwitchWorkspace(id.clone()));
                        }))
                        .into_any_element()
                }));
            }
        }
        entries.push(MenuEntry::new(open, cx, |row| {
            row.debug_selector(|| "workspace-menu-open".into())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_workspace_menu(cx);
                    this.open_project(window, cx);
                }))
                .into_any_element()
        }));
        let clone = spec(
            "workspace-clone".into(),
            "Git からクローン…".into(),
            Some(IconName::Git),
            false,
            false,
        );
        entries.push(MenuEntry::new(clone, cx, |row| row.into_any_element()));
        let rename = spec(
            "workspace-rename".into(),
            "ワークスペース名を変更…".into(),
            Some(IconName::Pencil),
            false,
            true,
        );
        entries.push(MenuEntry::new(rename, cx, |row| row.into_any_element()));
        let heading = spec(
            "workspace-recent-title".into(),
            "最近のワークスペース".into(),
            Some(IconName::History),
            false,
            true,
        );
        entries.push(MenuEntry::new(heading, cx, |row| row.into_any_element()));
        let mut recent = Vec::new();
        if let Some(root) = &self.session.root {
            recent.push(root.clone());
        }
        for root in &self.session.recent_workspaces {
            if !recent.contains(root) {
                recent.push(root.clone());
            }
        }
        recent.truncate(8);
        if recent.is_empty() {
            let empty = spec(
                "workspace-recent-empty".into(),
                "履歴はありません".into(),
                None,
                false,
                false,
            );
            entries.push(MenuEntry::new(empty, cx, |row| row.into_any_element()));
        }
        for (index, root) in recent.into_iter().enumerate() {
            let name = root
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| root.display().to_string());
            let label = format!("{}  {}", name, root.display());
            let mut item = spec(
                format!("workspace-recent-{index}"),
                label,
                Some(IconName::Files),
                true,
                false,
            );
            item.selected = self.session.root.as_ref() == Some(&root);
            entries.push(MenuEntry::new(item, cx, |row| {
                row.debug_selector(move || format!("workspace-menu-recent-{index}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_workspace_menu(cx);
                        this.open_recent_workspace(root.clone(), window, cx);
                    }))
                    .into_any_element()
            }));
        }
        Menu::new("workspace-menu", entries)
            .debug_selector("workspace-menu-panel")
            .max_height((window.viewport_size().height - px(16.)).max(px(0.)))
    }
}
