use super::*;

impl Shell {
    pub(super) fn render_placeholder(
        &self,
        position: ZonePosition,
        picker_open: bool,
        open_button_id: String,
        on_open_tool: impl Fn(&mut Shell, &ClickEvent, &mut Window, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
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
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(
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
                            .child(
                                div()
                                    .id(ElementId::Name(open_button_id.into()))
                                    .debug_selector({
                                        let debug = match position {
                                            ZonePosition::Main => "empty-panel-open".to_owned(),
                                            _ => format!("empty-zone-open-{position:?}"),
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
                                    .on_click(cx.listener(on_open_tool)),
                            ),
                    ),
            )
    }
}

pub(super) fn workspace_action(
    id: &'static str,
    icon: &'static str,
    label: String,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .w(tokens::size::NARROW_PANEL_WIDTH)
        .h(px(96.0))
        .p(tokens::spacing::MD)
        .rounded(tokens::radius::SURFACE)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .bg(colors.surface_raised)
        .hover(move |style| style.bg(colors.surface_hover))
        .cursor_pointer()
        .flex()
        .flex_col()
        .justify_between()
        .text_color(colors.text_primary)
        .child(
            div()
                .text_size(tokens::typography::FONT_2XL)
                .line_height(tokens::typography::LINE_HEIGHT_XL)
                .text_color(colors.text_secondary)
                .child(icon),
        )
        .child(
            div()
                .text_size(tokens::typography::FONT_MD)
                .line_height(tokens::typography::LINE_HEIGHT_MD)
                .child(label),
        )
}
