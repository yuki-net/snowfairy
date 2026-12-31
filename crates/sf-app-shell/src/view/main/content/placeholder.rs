use super::*;
use sf_ui_kit::components::{ButtonOptions, ButtonSize, ButtonVariant, button_with};

pub(super) struct PlaceholderOptions {
    pub(super) position: ZonePosition,
    pub(super) picker_open: bool,
    pub(super) open_button_id: String,
    pub(super) trigger_key: String,
    pub(super) panel_id: Option<PanelId>,
}

impl Shell {
    pub(super) fn render_placeholder(
        &self,
        options: PlaceholderOptions,
        on_open_tool: impl Fn(&mut Shell, &ClickEvent, &mut Window, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let PlaceholderOptions {
            position,
            picker_open,
            open_button_id,
            trigger_key,
            panel_id,
        } = options;
        let label_key = match position {
            ZonePosition::Left => "panel.left",
            ZonePosition::Bottom => "panel.bottom",
            ZonePosition::Right => "panel.right",
            ZonePosition::Main => "panel.main",
        };
        let rotation = match position {
            ZonePosition::Left | ZonePosition::Main => 0.0,
            ZonePosition::Bottom => std::f32::consts::FRAC_PI_2,
            ZonePosition::Right => std::f32::consts::PI,
        };
        let colors = theme::colors(cx);
        let button = div()
            .id(ElementId::Name(open_button_id.into()))
            .debug_selector({
                let debug = if panel_id.is_some() {
                    "empty-panel-open".to_owned()
                } else {
                    format!("empty-zone-open-{position:?}")
                };
                move || debug.clone()
            })
            .h(tokens::size::BUTTON_FIELD)
            .px(tokens::spacing::XS)
            .rounded(tokens::radius::INSET)
            .border_1()
            .border_color(if picker_open {
                colors.focus_outline
            } else {
                colors.border_default
            })
            .bg(colors.surface_floating)
            .flex()
            .items_center()
            .gap(px(6.0))
            .cursor_pointer()
            .text_size(tokens::typography::FONT_SM)
            .text_color(colors.text_primary)
            .hover(move |style| style.bg(colors.surface_hover))
            .child(self.t("panel.open-tool"))
            .child(
                Icon::new(if picker_open {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                })
                .size(tokens::size::ICON_SM),
            )
            .on_click(cx.listener(on_open_tool));
        let store = self.tool_picker_trigger_bounds.clone();
        let open_button = div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(rect) = bounds.first() {
                    store.borrow_mut().insert(trigger_key.clone(), *rect);
                }
            })
            .child(button);
        let mut root = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden();
        if let Some(panel_id) = panel_id {
            let mut options = ButtonOptions::new(ButtonSize::Xs);
            options.variant = ButtonVariant::Ghost;
            options.icon_only = true;
            let close_target = panel_id.clone();
            let close = button_with(
                "empty-panel-close",
                Icon::new(IconName::X)
                    .size(px(14.0))
                    .color(colors.text_secondary),
                options,
                cx,
            )
            .debug_selector(|| "empty-panel-close".into())
            .absolute()
            .top(px(6.0))
            .left(px(6.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.close_empty_panel(close_target.clone(), cx);
            }));
            let context_target = panel_id;
            root = root
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_panel_context(context_target.clone(), event.position, cx);
                    }),
                )
                .child(close);
        }
        root.child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(24.0))
                .px(tokens::spacing::MD)
                .child(
                    div().text_color(colors.text_primary).child(
                        Icon::new(IconName::PanelLeft)
                            .size(px(24.0))
                            .with_rotation(rotation),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(tokens::spacing::MD)
                        .child(
                            div()
                                .text_size(tokens::typography::FONT_MD)
                                .line_height(tokens::typography::LINE_HEIGHT_MD)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(colors.text_primary)
                                .child(self.t(label_key)),
                        )
                        .child(
                            div()
                                .max_w(px(220.0))
                                .text_size(tokens::typography::FONT_SM)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(colors.text_secondary)
                                .child(self.t("panel.empty-desc")),
                        )
                        .child(open_button),
                ),
        )
    }
}
