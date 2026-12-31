use crate::view::components::{Icon, IconName, TextStyle, text};
use crate::view::features::settings::*;
use gpui::{div, prelude::*, px};
use sf_ui_kit::tokens;

impl SettingsFeature {
    pub(in crate::view::features::settings) fn render_extension_section_header(
        &self,
        label_key: &str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        div()
            .w_full()
            .flex()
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
                    .child(self.t(label_key)),
            )
            .child(
                div()
                    .text_size(tokens::typography::FONT_CAPTION)
                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                    .text_color(colors.text_tertiary)
                    .child(count.to_string()),
            )
    }

    pub(super) fn render_extension_list(
        &self,
        entries: Vec<sf_app_core::state::HostExtension>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div().w_full().flex().flex_col().gap(px(2.0)).children(
            entries
                .into_iter()
                .enumerate()
                .map(|(index, entry)| self.render_extension_list_row(index, entry, cx)),
        )
    }

    fn render_extension_list_row(
        &self,
        index: usize,
        entry: sf_app_core::state::HostExtension,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let colors = theme::colors(cx);
        let entry_id = entry.id.clone();
        let capability_id = entry.id.clone();
        let current = match entry.active {
            Some(true) => self.t("settings.extensions.active"),
            Some(false) => self.t("settings.extensions.inactive"),
            None => self.t("settings.extensions.unknown"),
        };
        let next = if entry.enabled {
            self.t("settings.extensions.next-on")
        } else {
            self.t("settings.extensions.next-off")
        };
        let subtitle = format!("v{} · {} · {}", entry.version, current, next);
        let action = if Self::bundled_badge_shown(&entry) {
            self.render_bundled_badge(&entry.id, cx)
        } else {
            self.render_extension_action(
                entry.id.clone(),
                entry.enabled,
                entry.installed && !entry.incompatible,
                cx,
            )
        };
        let mut row = div()
            .id(("extension-row", index))
            .debug_selector({
                let entry_id = entry_id.clone();
                move || format!("extension-row-{entry_id}")
            })
            .w_full()
            .min_w(px(0.0))
            .h(px(44.0))
            .pl(px(6.0))
            .pr(tokens::spacing::XS)
            .rounded(tokens::radius::CONTROL)
            .flex()
            .items_center()
            .gap(tokens::spacing::SM)
            .hover(move |style| style.bg(colors.surface_hover))
            .child(
                div()
                    .size(px(24.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(IconName::Blocks)
                            .size(px(16.0))
                            .color(colors.text_secondary),
                    ),
            )
            .child(
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(0.0))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(tokens::typography::FONT_BODY)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(colors.text_primary)
                            .child(entry.id.clone()),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .text_color(colors.text_secondary)
                            .child(subtitle),
                    ),
            );
        if entry.installed && !entry.incompatible {
            row = row.child(
                text(
                    TextStyle::Link,
                    self.t("settings.extensions.permissions"),
                    cx,
                )
                .flex_shrink_0()
                .id(gpui::SharedString::from(format!(
                    "capabilities-{capability_id}"
                )))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.manage_capabilities(capability_id.clone(), None, cx)
                })),
            );
        }
        row.child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(tokens::spacing::XS)
                .child(action),
        )
        .into_any_element()
    }
}
