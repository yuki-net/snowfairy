use super::*;
use crate::view::components::{
    ButtonTone, TextStyle, dialog_card, modal_backdrop, text, text_button, toast,
};

impl Render for UpdateFeature {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((version, notes_url, generation)) = self.consent() {
            let version = version.to_owned();
            let notes_url = notes_url.to_owned();
            // 同意画面を表示したら focus を移す。キーボードだけでも同意・辞退できる。
            if !self.focused {
                crate::view::gpui_compat::focus(window, &self.focus, cx);
                self.focused = true;
            }
            return modal_backdrop()
                .id("update-consent")
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    this.consent_key(event, cx);
                }))
                .child(
                    dialog_card(cx)
                        .child(text(
                            TextStyle::PageTitle,
                            self.t("update.consent.title"),
                            cx,
                        ))
                        .child(text(
                            TextStyle::Body,
                            self.t("update.consent.message")
                                .replace("{version}", &version),
                            cx,
                        ))
                        .child(text(
                            TextStyle::Muted,
                            self.t("update.consent.scope")
                                .replace("{generation}", &generation.to_string()),
                            cx,
                        ))
                        .child(text(
                            TextStyle::Muted,
                            self.t("update.consent.credentials"),
                            cx,
                        ))
                        .child(text(TextStyle::Caption, notes_url, cx))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    text_button(
                                        "update-consent-decline",
                                        self.t("update.consent.decline"),
                                        ButtonTone::Outlined,
                                        true,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.dismiss(cx);
                                        },
                                    )),
                                )
                                .child(
                                    text_button(
                                        "update-consent-accept",
                                        self.t("update.consent.accept"),
                                        ButtonTone::Selected,
                                        true,
                                        cx,
                                    )
                                    .text_color(theme::colors(cx).text_accent)
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.controller.consent_breaking();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                )
                .into_any_element();
        }
        self.focused = false;
        match self.notice() {
            Some((title, message)) => toast("update-notice", cx)
                .child(text(TextStyle::Strong, title, cx))
                .child(text(TextStyle::Caption, message, cx))
                .into_any_element(),
            None => div().into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Off;
    impl UpdateController for Off {
        fn check(&self) {}
        fn consent_breaking(&self) {}
        fn dismiss_breaking(&self) {}
    }

    fn feature(cx: &mut gpui::TestAppContext, status: UpdateStatus) -> UpdateFeature {
        let focus = cx.update(|cx| cx.focus_handle());
        UpdateFeature {
            controller: std::sync::Arc::new(Off),
            watch: UpdateWatch::new(),
            status,
            locale: Localizer::bundled(),
            settings_changed: None,
            focus,
            focused: false,
        }
    }

    #[gpui::test]
    fn only_axis_b_shows_the_consent_screen(cx: &mut gpui::TestAppContext) {
        let breaking = feature(
            cx,
            UpdateStatus::Breaking {
                version: "1.0.0".into(),
                notes_url: "https://example.invalid".into(),
                current_generation: 1,
            },
        );
        assert!(breaking.consent().is_some());
        assert!(breaking.notice().is_none());

        // 軸A の適用は確認せず、次回起動の案内だけを出す。
        let staged = feature(
            cx,
            UpdateStatus::Staged {
                version: "0.2.0".into(),
                breaking: false,
            },
        );
        assert!(staged.consent().is_none());
        assert!(staged.notice().is_some());
    }

    #[gpui::test]
    fn failures_and_idle_show_nothing(cx: &mut gpui::TestAppContext) {
        for status in [
            UpdateStatus::Idle,
            UpdateStatus::Checking,
            UpdateStatus::Failed {
                message: "offline".into(),
            },
        ] {
            let feature = feature(cx, status);
            assert!(feature.consent().is_none());
            assert!(feature.notice().is_none());
        }
    }
}
