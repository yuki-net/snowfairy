use crate::view::components::{
    Icon, IconName, ScrollAxis, TextStyle, action_button_with_id, badge, scroll_viewport, text,
};
use crate::view::features::settings::*;
use gpui::{Context, div, px};
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    pub(super) fn render_extensions_view_detail(
        &self,
        entry: Option<&sf_app_core::state::HostExtension>,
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
                .text_color(theme::colors(cx).text_tertiary)
                .child(self.t("extensions.detail.empty"));
        };
        let colors = theme::colors(cx);
        let entry_id = entry.id.clone();
        let enabled = entry.enabled;
        let can_toggle = self.can_manage_extensions() && entry.installed && !entry.incompatible;
        let toggle_label = self.t(if enabled {
            "settings.extensions.disable"
        } else {
            "settings.extensions.enable"
        });
        let next = if enabled {
            self.t("settings.extensions.next-on")
        } else {
            self.t("settings.extensions.next-off")
        };
        let header = div()
            .w_full()
            .flex()
            .items_start()
            .gap_3()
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
                        Icon::new(IconName::Blocks)
                            .size(px(24.0))
                            .color(colors.text_secondary),
                    ),
            )
            .child(
                div()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .text_size(tokens::typography::FONT_TITLE)
                                    .line_height(tokens::typography::LINE_HEIGHT_TITLE)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(colors.text_primary)
                                    .child(entry.id.clone()),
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
                            .when(entry.enabled, |row| {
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
                            .text_size(tokens::typography::FONT_CAPTION)
                            .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                            .text_color(colors.text_tertiary)
                            .child(format!(
                                "{} {}",
                                self.t("extensions.meta.version"),
                                entry.version
                            )),
                    ),
            );

        let mut actions = div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .when(can_toggle, |row| {
                let id = entry_id.clone();
                let debug_id = id.clone();
                let label = toggle_label.clone();
                row.child(
                    action_button_with_id(
                        gpui::SharedString::from(format!("extensions-view-toggle-{id}")),
                        label,
                        true,
                        cx,
                    )
                    .debug_selector(move || format!("extensions-view-toggle-{debug_id}"))
                    .when(!self.extension_management_busy, |button| {
                        button.on_click(cx.listener(move |this, _, _, cx| {
                            this.set_extension_enabled(id.clone(), !enabled, cx)
                        }))
                    }),
                )
            })
            .when(!can_toggle && entry.installed, |row| {
                row.child(text(
                    TextStyle::Caption,
                    self.t("settings.extensions.read-only"),
                    cx,
                ))
            });
        if entry.installed && !entry.incompatible {
            let capability_id = entry.id.clone();
            actions = actions.child(
                text(
                    TextStyle::Muted,
                    self.t("settings.extensions.permissions"),
                    cx,
                )
                .id(gpui::SharedString::from(format!(
                    "capabilities-{capability_id}"
                )))
                .cursor_pointer()
                .hover(move |style| style.text_color(colors.text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.manage_capabilities(capability_id.clone(), None, cx)
                })),
            );
        }

        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .pb_6()
            .child(header)
            .child(actions)
            .child(text(TextStyle::Caption, next, cx))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .border_t_1()
                    .border_color(colors.border_default)
                    .pt_3(),
            );
        body = body.child(
            div()
                .w_full()
                .text_size(tokens::typography::FONT_BODY)
                .line_height(tokens::typography::LINE_HEIGHT_BODY)
                .text_color(colors.text_secondary)
                .child(self.t("extensions.detail.no-readme")),
        );
        if let Some(info) = &self.capability_info
            && info.id == entry.id
        {
            body = body.child(self.render_extension_capabilities_panel(info, cx));
        }
        scroll_viewport(
            "extensions-view-detail-scroll",
            ScrollAxis::Vertical,
            &self.extensions_detail_scroll,
            body,
            cx,
        )
        .size_full()
    }
}
