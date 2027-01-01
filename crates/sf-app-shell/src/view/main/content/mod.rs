use super::*;

mod placeholder;

impl Shell {
    pub(super) fn render_empty_panel(
        &self,
        panel_id: crate::PanelId,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(position) = self.shell.layout.zone_for_panel(&panel_id) else {
            return div();
        };
        let picker_open = self
            .shell
            .tool_picker
            .as_ref()
            .is_some_and(|target| *target == PickerTarget::Panel(panel_id.clone()));
        let target = panel_id.clone();
        let trigger_key = PickerTarget::Panel(panel_id.clone()).trigger_key();
        self.render_placeholder(
            placeholder::PlaceholderOptions {
                position,
                picker_open,
                open_button_id: format!("open-tool-{}", panel_id.as_str()),
                trigger_key,
                panel_id: Some(panel_id),
            },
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
            placeholder::PlaceholderOptions {
                position,
                picker_open,
                open_button_id: debug_id,
                trigger_key,
                panel_id: None,
            },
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
}
