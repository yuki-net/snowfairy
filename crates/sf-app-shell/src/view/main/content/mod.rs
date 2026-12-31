use super::*;

mod placeholder;
use placeholder::workspace_action;

impl Shell {
    pub(super) fn render_empty_panel(
        &self,
        panel_id: crate::PanelId,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(position) = self.shell.layout.zone_for_panel(&panel_id) else {
            return div();
        };
        if position == ZonePosition::Main {
            return self.render_main_empty_panel(cx);
        }
        let picker_open = self
            .shell
            .tool_picker
            .as_ref()
            .is_some_and(|target| *target == PickerTarget::Panel(panel_id.clone()));
        let target = panel_id.clone();
        let trigger_key = PickerTarget::Panel(panel_id.clone()).trigger_key();
        self.render_placeholder(
            position,
            picker_open,
            format!("open-tool-{}", panel_id.as_str()),
            trigger_key,
            move |this, event, window, cx| {
                this.open_tool_picker(target.clone(), event.position(), window, cx);
            },
            cx,
        )
    }

    pub(super) fn render_empty_zone(
        &self,
        position: ZonePosition,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let picker_open = self
            .shell
            .tool_picker
            .as_ref()
            .is_some_and(|target| *target == PickerTarget::Zone(position));
        let debug_id = format!("empty-zone-{position:?}");
        let trigger_key = PickerTarget::Zone(position).trigger_key();
        self.render_placeholder(
            position,
            picker_open,
            debug_id,
            trigger_key,
            move |this, event, window, cx| {
                this.open_empty_zone_picker(position, event.position(), window, cx);
            },
            cx,
        )
    }

    pub(super) fn render_document_content(
        &self,
        document: &sf_protocol::ids::DocumentId,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        if self.session.active_document_id() == Some(document) {
            div().size_full().child(self.document_view.clone())
        } else {
            text_empty_state(
                IconName::Files,
                "Document",
                Some("Select the document tab to edit".into()),
                cx,
            )
        }
    }
    pub(super) fn render_tool_content(
        &self,
        view: &ViewId,
        instance: &sf_protocol::extension_ui::ViewInstanceId,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        if view.as_str() == crate::model::ids::VIEW_TOOLBAR_CUSTOMIZE {
            return self.render_toolbar_customize_content(cx);
        }
        // 個体の実体は View の種類に依存せずレジストリが解決する。
        match self.feature_registry.instance_view(instance) {
            Some(entity) => div()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(entity.clone()),
            None => text_empty_state(
                IconName::HelpCircle,
                "Unknown view",
                Some(view.as_str().to_owned().into()),
                cx,
            ),
        }
    }
    /// Renders a no-tabs placeholder for detached windows, or workspace actions and recent roots.
    pub(super) fn render_main_empty_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        if self.detached {
            return div().size_full().child(text_empty_state(
                IconName::AppWindow,
                sf_protocol::app_identity::DESKTOP.display_name,
                Some("タブがありません".into()),
                cx,
            ));
        }
        let current_workspace = if self.session.workspace_root().is_some() {
            self.session.workspace_root().map(ToOwned::to_owned)
        } else {
            None
        };
        let mut recent_workspaces = Vec::<std::path::PathBuf>::new();
        if let Some(root) = current_workspace.clone() {
            recent_workspaces.push(root);
        }
        for root in &self.session.recent_workspaces {
            if !recent_workspaces.contains(root) {
                recent_workspaces.push(root.clone());
            }
        }
        recent_workspaces.truncate(8);
        let has_recent_workspaces = !recent_workspaces.is_empty();
        let colors = theme::colors(cx);

        div().flex_1().w_full().h_full().child(
            div()
                .id("main-empty-panel")
                .flex_1()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .py_8()
                .gap_5()
                .child(
                    div()
                        .w(tokens::size::WELCOME_CONTENT_WIDTH)
                        .max_w_full()
                        .text_size(tokens::typography::FONT_2XL)
                        .line_height(tokens::typography::LINE_HEIGHT_2XL)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(colors.text_primary)
                        .child(self.t("workspace.title")),
                )
                .child(
                    div()
                        .w(tokens::size::WELCOME_CONTENT_WIDTH)
                        .max_w_full()
                        .flex()
                        .gap_3()
                        .child(
                            workspace_action("workspace-open", "▱", self.t("workspace.open"), cx)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_project(window, cx);
                                })),
                        )
                        .child(
                            workspace_action("workspace-clone", "⧉", self.t("workspace.clone"), cx)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clone_from_git(window, cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .w(tokens::size::WELCOME_CONTENT_WIDTH)
                        .max_w_full()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(recent_workspaces.into_iter().enumerate().map(
                            |(index, root)| {
                                let selected = current_workspace.as_ref() == Some(&root);
                                let open_root = root.clone();
                                let name = root
                                    .file_name()
                                    .and_then(|name| name.to_str())
                                    .unwrap_or("Workspace")
                                    .to_owned();
                                div()
                                    .id(("recent-workspace", index))
                                    .w_full()
                                    .px(tokens::spacing::MD)
                                    .py(tokens::spacing::MD)
                                    .rounded(tokens::radius::CONTROL)
                                    .border_1()
                                    .border_color(if selected {
                                        colors.accent_base
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .bg(if selected {
                                        colors.selection_row
                                    } else {
                                        colors.surface_raised
                                    })
                                    .when(!selected, |row| {
                                        row.hover(move |style| style.bg(colors.surface_hover))
                                    })
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .text_color(colors.text_primary)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_recent_workspace(open_root.clone(), window, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_size(tokens::typography::FONT_MD)
                                            .line_height(tokens::typography::LINE_HEIGHT_MD)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(tokens::typography::FONT_CAPTION)
                                            .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                                            .text_color(colors.text_secondary)
                                            .child(root.display().to_string()),
                                    )
                            },
                        )),
                )
                .when(!has_recent_workspaces, |content| {
                    content.child(
                        div()
                            .text_size(tokens::typography::FONT_SM)
                            .text_color(colors.text_secondary)
                            .child(self.t("workspace.no-recent")),
                    )
                }),
        )
    }
}
