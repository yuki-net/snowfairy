use super::*;
use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, DialogWidth, button_with, dialog_backdrop,
    dialog_footer, dialog_header, dialog_panel,
};
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    pub(crate) fn render_web_dialog(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (id, name) = self.web_revoke_pending.clone()?;
        let colors = theme::colors(cx);
        let header = dialog_header(
            self.t("settings.host.client-revoke-title"),
            cx.listener(|this, _, _, cx| {
                this.web_revoke_pending = None;
                cx.notify();
            }),
            cx,
        );
        let body = div()
            .text_size(tokens::typography::FONT_SM)
            .line_height(tokens::typography::LINE_HEIGHT_SM)
            .text_color(colors.text_secondary)
            .child(
                self.t("settings.host.client-revoke-confirm")
                    .replace("{client}", &name),
            );
        let mut cancel_options = ButtonOptions::new(ButtonSize::Sm);
        cancel_options.variant = ButtonVariant::Soft;
        let cancel = button_with(
            "host-revoke-cancel",
            self.t("settings.cancel"),
            cancel_options,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.web_revoke_pending = None;
            cx.notify();
        }));
        let mut revoke_options = ButtonOptions::new(ButtonSize::Sm);
        revoke_options.variant = ButtonVariant::Danger;
        let revoke = button_with(
            "host-revoke-confirm",
            self.t("settings.host.client-revoke"),
            revoke_options,
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.web_revoke_pending = None;
            this.web_request(WebOperation::Revoke(id.clone()), cx);
        }));
        let card = dialog_panel("host-revoke-dialog", DialogWidth::Sm, cx)
            .debug_selector(|| "host-revoke-dialog".into())
            .child(header)
            .child(body)
            .child(dialog_footer().child(cancel).child(revoke));
        Some(
            dialog_backdrop("host-revoke-backdrop")
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.web_revoke_pending = None;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }
}
