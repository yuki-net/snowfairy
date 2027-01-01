use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, ControlVariant, Icon, IconName, button_with,
    paint_control, scroll_items_viewport, visual_state,
};
use crate::view::features::extensions_fixtures::{
    ExtensionEntry, ExtensionKind, ExtensionsSection,
};
use crate::view::features::settings::*;
use gpui::{Context, div, px};
use sf_ui_kit::{theme, tokens};

pub(super) fn icon_for_kind(kind: ExtensionKind) -> IconName {
    match kind {
        ExtensionKind::Theme => IconName::Palette,
        ExtensionKind::Language => IconName::Globe,
        ExtensionKind::Keymap => IconName::Keyboard,
        ExtensionKind::Tooling => IconName::Blocks,
    }
}

impl SettingsFeature {
    pub(super) fn render_extensions_view_list(
        &self,
        sections: &[ExtensionsSection],
        selected_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let mut content = div()
            .flex()
            .w_full()
            .flex_shrink_0()
            .flex_col()
            .gap(tokens::spacing::SM);
        for section in sections {
            let mut section_column = div()
                .id(gpui::SharedString::from(format!(
                    "extensions-section-{}",
                    section.id
                )))
                .flex()
                .w_full()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px(tokens::spacing::XS)
                        .pt(tokens::spacing::SM)
                        .pb(tokens::spacing::XS)
                        .child(
                            div()
                                .text_size(tokens::typography::FONT_CAPTION)
                                .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(colors.text_secondary)
                                .child(self.t(section.label_key)),
                        )
                        .child(
                            div()
                                .text_size(tokens::typography::FONT_CAPTION)
                                .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                                .text_color(colors.text_tertiary)
                                .child(section.entries.len().to_string()),
                        ),
                );
            for entry in &section.entries {
                section_column =
                    section_column.child(self.render_extensions_view_row(entry, selected_id, cx));
            }
            content = content.child(section_column);
        }
        if sections.is_empty() {
            content = content.child(
                div()
                    .px(tokens::spacing::XS)
                    .py(tokens::spacing::SM)
                    .text_size(tokens::typography::FONT_BODY)
                    .line_height(tokens::typography::LINE_HEIGHT_BODY)
                    .text_color(colors.text_tertiary)
                    .child(self.t("extensions.search.empty")),
            );
        }
        let on_scroll = |_: &gpui::ScrollWheelEvent, _: &mut gpui::Window, _: &mut gpui::App| {};
        div()
            .h_full()
            .min_h(px(0.0))
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .child(
                scroll_items_viewport(
                    "extensions-view-list-scroll",
                    &self.extensions_list_scroll,
                    vec![content],
                    px(0.0),
                    on_scroll,
                    cx,
                )
                .flex_1()
                .min_h(px(0.0)),
            )
    }

    fn render_extensions_view_row(
        &self,
        entry: &ExtensionEntry,
        selected_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let selected = selected_id == Some(entry.id.as_str());
        let installed = self.extensions_enabled.iter().any(|id| id == &entry.id);
        let paint = paint_control(
            ControlVariant::Row,
            visual_state(selected, false, false),
            cx,
        );
        let hover = paint.hover_background;
        let subtitle = if entry.bundled {
            format!(
                "{} · {}",
                entry.author,
                self.t("settings.extensions.bundled")
            )
        } else {
            entry.author.clone()
        };
        let entry_id = entry.id.clone();
        let debug_id = entry_id.clone();
        let control = div()
            .id(gpui::SharedString::from(format!(
                "extensions-view-row-{entry_id}"
            )))
            .debug_selector(move || format!("extensions-view-row-{debug_id}"))
            .h_full()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(paint.border)
            .bg(paint.background)
            .text_color(paint.text)
            .when_some(hover, |control, hover| {
                control.hover(move |style| style.bg(hover))
            })
            .on_click(cx.listener({
                let id = entry.id.clone();
                move |this, _, _, cx| {
                    this.extensions_selected = Some(id.clone());
                    this.extensions_list_open_narrow = false;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex()
                    .h_full()
                    .w_full()
                    .min_w(px(0.0))
                    .items_center()
                    .gap(tokens::spacing::SM)
                    .pr(tokens::spacing::XS)
                    .child(
                        div()
                            .size(px(24.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(icon_for_kind(entry.kind))
                                    .size(px(16.0))
                                    .color(colors.text_secondary),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(tokens::typography::FONT_SM)
                                    .line_height(tokens::typography::LINE_HEIGHT_SM)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(colors.text_primary)
                                    .child(entry.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(tokens::typography::FONT_XS)
                                    .line_height(tokens::typography::LINE_HEIGHT_XS)
                                    .text_color(colors.text_secondary)
                                    .child(subtitle),
                            ),
                    )
                    .when(!installed, |row| {
                        row.child(div().w(px(40.0)).flex_shrink_0())
                    }),
            );
        let mut options = ButtonOptions::new(ButtonSize::Sm);
        options.variant = ButtonVariant::Soft;
        let add_button = (!installed).then(|| {
            let id = entry.id.clone();
            button_with(
                gpui::ElementId::Name(format!("extensions-view-add-{}", entry.id).into()),
                self.t("extensions.action.add"),
                options,
                cx,
            )
            .debug_selector({
                let id = entry.id.clone();
                move || format!("extensions-view-add-{id}")
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_extension_enabled(id.clone(), cx);
            }))
        });
        div()
            .relative()
            .w_full()
            .min_w(px(0.0))
            .h(px(44.0))
            .child(control)
            .when_some(add_button, |row, button| {
                row.child(
                    div()
                        .absolute()
                        .right(tokens::spacing::XS)
                        .top(px(9.5))
                        .child(button),
                )
            })
    }
}
