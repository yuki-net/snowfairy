impl Render for UpdateFeature {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        if let Some((version, notes_url, generation)) = self.consent() {
            let version = version.to_owned();
            let notes_url = notes_url.to_owned();
            // 同意画面を表示したら focus を移す。キーボードだけでも同意・辞退できる。
            if !self.focused {
                crate::view::gpui_compat::focus(window, &self.focus, cx);
                self.focused = true;
            }
            return div()
                .id("update-consent")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x00000088))
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    this.consent_key(event, cx);
                }))
                .child(
                    crate::view::components::surface(crate::view::components::SurfaceVariant::Popover, cx)
                        .w(px(520.0))
                        .max_w(gpui::relative(0.9))
                        .p(px(20.0))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(colors.text_primary)
                                .child(self.t("update.consent.title")),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(colors.text_primary)
                                .child(
                                    self.t("update.consent.message")
                                        .replace("{version}", &version),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(colors.text_tertiary)
                                .child(
                                    self.t("update.consent.scope")
                                        .replace("{generation}", &generation.to_string()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(colors.text_tertiary)
                                .child(self.t("update.consent.credentials")),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(colors.text_tertiary)
                                .child(notes_url),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .id("update-consent-decline")
                                        .px_3()
                                        .py_2()
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(colors.border_default)
                                        .text_size(px(12.0))
                                        .text_color(colors.text_primary)
                                        .child(self.t("update.consent.decline"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.dismiss(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("update-consent-accept")
                                        .px_3()
                                        .py_2()
                                        .rounded(px(6.0))
                                        .bg(colors.button_background_selected)
                                        .text_size(px(12.0))
                                        .text_color(colors.text_accent)
                                        .child(self.t("update.consent.accept"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.controller.consent_breaking();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .into_any_element();
        }
        self.focused = false;
        match self.notice() {
            Some((title, message)) => div()
                .id("update-notice")
                .absolute()
                .bottom(px(16.0))
                .right(px(16.0))
                .max_w(px(360.0))
                .p(px(12.0))
                .rounded(tokens::radius::MENU)
                .border_1()
                .border_color(colors.floating_border)
                .bg(colors.floating_background)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(colors.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(colors.text_tertiary)
                        .child(message),
                )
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
