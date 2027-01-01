use super::*;
use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, button_with,
};
use gpui::App;
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    pub(super) fn render_invite_section(
        &self,
        web: &WebState,
        available: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let mut create_options = ButtonOptions::new(ButtonSize::Md);
        create_options.variant = ButtonVariant::Outline;
        create_options.primary = true;
        create_options.disabled = !(available && web.selected.is_some());
        let create = button_with(
            "web-invite",
            self.t("settings.host.invite-create"),
            create_options,
            cx,
        )
        .debug_selector(|| "web-invite".into())
        .when(available && web.selected.is_some(), |button| {
            button.on_click(cx.listener(|this, _, _, cx| {
                this.web_request(WebOperation::Invite, cx);
            }))
        });
        let url = web.connection_url.clone();
        let shown = url.clone().unwrap_or_else(|| "-".to_owned());
        let copy_value = url.clone().unwrap_or_default();
        let copyable = url.is_some();
        let mut copy_options = ButtonOptions::new(ButtonSize::Sm);
        copy_options.variant = ButtonVariant::Soft;
        copy_options.icon_only = true;
        copy_options.disabled = !copyable;
        let copy = button_with(
            "web-invite-copy",
            Icon::new(IconName::Copy)
                .size(px(14.0))
                .color(colors.text_secondary),
            copy_options,
            cx,
        )
        .debug_selector(|| "web-invite-copy".into())
        .when(copyable, |button| {
            button.on_click(cx.listener(move |this, _, _, cx| {
                let copied = this.t("settings.web.copied");
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_value.clone()));
                if let Some(web) = &mut this.web {
                    web.message = copied;
                }
                cx.notify();
            }))
        });
        div()
            .w_full()
            .min_w(px(0.0))
            .pr(px(36.0))
            .flex()
            .flex_col()
            .gap(tokens::spacing::SM)
            .child(div().flex().justify_end().child(create))
            .child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(tokens::spacing::SM)
                    .rounded(tokens::radius::CONTROL)
                    .border_1()
                    .border_color(colors.border_default)
                    .bg(colors.surface_floating)
                    .px(tokens::spacing::MD)
                    .py(tokens::spacing::SM)
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .text_color(if copyable {
                                colors.text_secondary
                            } else {
                                colors.text_tertiary
                            })
                            .child(shown),
                    )
                    .child(div().flex_shrink_0().child(copy)),
            )
    }

    pub(super) fn render_clients_section(
        &self,
        web: &WebState,
        available: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let mut column = div().w_full().min_w(px(0.0)).pr(px(36.0)).flex().flex_col();
        for (index, device) in web.devices.iter().enumerate() {
            let can_revoke = available && !device.is_current && device.status != "revoked";
            let id = device.id.clone();
            let name = device.name.clone();
            let kind_label = self.t(&format!("settings.client-kind.{}", device.kind));
            let subtitle = format!("{kind_label} · {}", device.status);
            let action = if device.is_current {
                div()
                    .text_size(tokens::typography::FONT_CAPTION)
                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                    .text_color(colors.text_tertiary)
                    .child(self.t("settings.web.this-device"))
                    .into_any_element()
            } else {
                let mut options = ButtonOptions::new(ButtonSize::Sm);
                options.variant = ButtonVariant::Outline;
                options.icon_only = true;
                options.disabled = !can_revoke;
                button_with(
                    gpui::ElementId::Name(format!("web-revoke-{index}").into()),
                    Icon::new(IconName::X)
                        .size(px(12.0))
                        .color(colors.text_secondary),
                    options,
                    cx,
                )
                .debug_selector(move || format!("web-revoke-{index}"))
                .when(can_revoke, |button| {
                    button.on_click(cx.listener(move |this, _, _, cx| {
                        this.web_revoke_pending = Some((id.clone(), name.clone()));
                        cx.notify();
                    }))
                })
                .into_any_element()
            };
            column = column.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(tokens::spacing::MD)
                    .border_t_1()
                    .border_color(colors.border_default)
                    .py(tokens::spacing::SM)
                    .child(
                        div()
                            .flex()
                            .min_w(px(0.0))
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(tokens::typography::FONT_SM)
                                    .line_height(tokens::typography::LINE_HEIGHT_SM)
                                    .text_color(colors.text_primary)
                                    .child(device.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(tokens::typography::FONT_CAPTION)
                                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                                    .text_color(colors.text_tertiary)
                                    .child(subtitle),
                            ),
                    )
                    .child(div().flex_shrink_0().child(action)),
            );
        }
        column
    }

    pub(super) fn web_section_label(&self, key: &str, cx: &App) -> gpui::Div {
        div()
            .text_size(tokens::typography::FONT_SM)
            .line_height(tokens::typography::LINE_HEIGHT_SM)
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme::colors(cx).text_secondary)
            .child(self.t(key))
    }
}
