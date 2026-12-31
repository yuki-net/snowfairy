use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, badge, button_with, scroll_items_viewport,
};
use crate::view::features::extensions_fixtures::{ExtensionEntry, format_count, format_updated_at};
use crate::view::features::settings::*;
use gpui::{Context, div, px};
use sf_ui_kit::markdown::markdown_document;
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    fn extension_is_enabled(&self, id: &str) -> bool {
        self.extensions_enabled.iter().any(|enabled| enabled == id)
    }

    pub(super) fn render_extensions_view_detail(
        &self,
        entry: Option<&ExtensionEntry>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let Some(entry) = entry else {
            return div()
                .flex()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .flex_1()
                .items_start()
                .pt_2()
                .text_size(tokens::typography::FONT_BODY)
                .line_height(tokens::typography::LINE_HEIGHT_BODY)
                .text_color(theme::colors(cx).text_tertiary)
                .child(self.t("extensions.detail.empty"));
        };
        let colors = theme::colors(cx);
        let installed = self.extension_is_enabled(&entry.id);
        let mut meta = vec![format!(
            "{} {}",
            self.t("extensions.meta.version"),
            entry.version
        )];
        if entry.stars > 0 {
            meta.push(format!(
                "{} {}",
                self.t("extensions.meta.stars"),
                format_count(entry.stars)
            ));
        }
        if entry.downloads > 0 {
            meta.push(format!(
                "{} {}",
                self.t("extensions.meta.downloads"),
                format_count(entry.downloads)
            ));
        }
        if !entry.updated_at.is_empty() {
            meta.push(format!(
                "{} {}",
                self.t("extensions.meta.updated"),
                format_updated_at(&entry.updated_at)
            ));
        }
        let header = div()
            .flex()
            .w_full()
            .items_start()
            .gap(tokens::spacing::MD)
            .child(
                div()
                    .size(px(40.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(tokens::radius::SURFACE)
                    .bg(colors.surface_raised)
                    .child(
                        Icon::new(super::list::icon_for_kind(entry.kind))
                            .size(px(24.0))
                            .color(colors.text_secondary),
                    ),
            )
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_col()
                    .gap(tokens::spacing::XS)
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_wrap()
                            .items_center()
                            .gap(tokens::spacing::SM)
                            .child(
                                div()
                                    .text_size(tokens::typography::FONT_TITLE)
                                    .line_height(tokens::typography::LINE_HEIGHT_TITLE)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(colors.text_primary)
                                    .child(entry.name.clone()),
                            )
                            .when(entry.bundled, |row| {
                                row.child(
                                    badge(
                                        gpui::SharedString::from(format!(
                                            "extensions-view-bundled-{}",
                                            entry.id
                                        )),
                                        self.t("settings.extensions.bundled"),
                                        cx,
                                    )
                                    .flex_shrink_0(),
                                )
                            })
                            .when(installed, |row| {
                                row.child(
                                    badge(
                                        gpui::SharedString::from(format!(
                                            "extensions-view-active-{}",
                                            entry.id
                                        )),
                                        self.t("settings.extensions.active"),
                                        cx,
                                    )
                                    .flex_shrink_0(),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .text_color(colors.text_secondary)
                            .child(entry.author.clone()),
                    )
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_CAPTION)
                            .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                            .text_color(colors.text_tertiary)
                            .child(meta.join(" · ")),
                    ),
            );
        let mut toggle_options = ButtonOptions::new(ButtonSize::Md);
        toggle_options.variant = ButtonVariant::Outline;
        toggle_options.primary = true;
        let toggle_id = entry.id.clone();
        let toggle_label = if installed {
            self.t("settings.extensions.disable")
        } else {
            self.t("extensions.action.add")
        };
        let toggle = button_with(
            gpui::ElementId::Name(format!("extensions-view-toggle-{}", entry.id).into()),
            toggle_label,
            toggle_options,
            cx,
        )
        .debug_selector({
            let id = entry.id.clone();
            move || format!("extensions-view-toggle-{id}")
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_extension_enabled(toggle_id.clone(), cx);
        }));
        let repository_link = entry.repository.clone().map(|repository| {
            let href = format!("https://github.com/{repository}");
            div()
                .id(gpui::SharedString::from(format!(
                    "extensions-view-repository-{}",
                    entry.id
                )))
                .flex()
                .h(px(28.0))
                .items_center()
                .rounded(tokens::radius::CONTROL)
                .px(tokens::spacing::SM)
                .text_size(tokens::typography::FONT_SM)
                .line_height(tokens::typography::LINE_HEIGHT_SM)
                .text_color(colors.text_secondary)
                .cursor_pointer()
                .hover(move |style| {
                    style
                        .bg(colors.surface_hover)
                        .text_color(colors.text_primary)
                })
                .on_click(move |_, _, cx| cx.open_url(&href))
                .child(self.t("extensions.action.repository"))
        });
        let next = if installed {
            self.t("settings.extensions.next-on")
        } else {
            self.t("settings.extensions.next-off")
        };
        let body = div()
            .flex()
            .w_full()
            .flex_col()
            .gap(tokens::spacing::LG)
            .pb(px(24.0))
            .child(header)
            .child(
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .gap(tokens::spacing::SM)
                    .child(toggle)
                    .children(repository_link),
            )
            .child(
                div()
                    .text_size(tokens::typography::FONT_CAPTION)
                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                    .text_color(colors.text_tertiary)
                    .child(next),
            )
            .child(
                div()
                    .flex()
                    .min_w(px(0.0))
                    .flex_col()
                    .border_t_1()
                    .border_color(colors.border_default)
                    .pt(tokens::spacing::MD)
                    .child(markdown_document(&entry.readme, cx)),
            );
        let on_scroll = |_: &gpui::ScrollWheelEvent, _: &mut gpui::Window, _: &mut gpui::App| {};
        div()
            .flex()
            .min_h(px(0.0))
            .min_w(px(0.0))
            .flex_1()
            .flex_col()
            .child(
                scroll_items_viewport(
                    "extensions-view-detail-scroll",
                    &self.extensions_detail_scroll,
                    vec![body],
                    px(0.0),
                    on_scroll,
                    cx,
                )
                .flex_1()
                .min_h(px(0.0)),
            )
    }
}
