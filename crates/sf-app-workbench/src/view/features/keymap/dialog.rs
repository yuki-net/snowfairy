use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, px};

use super::feature::{KeymapFeature, localizer, translate};
use super::keystroke::{keystroke_label, normalize_keystroke};
use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, DialogWidth, button_with, dialog_backdrop,
    dialog_footer, dialog_header, dialog_panel, form,
};
use sf_ui_kit::{theme, tokens};

impl KeymapFeature {
    pub(crate) fn render_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let target = self.capture.clone()?;
        let locale = localizer(cx);
        let label_key = sf_app_shell::chrome::declaration::find_command(&target.command_id)
            .map(|command| command.label)
            .unwrap_or("");
        let action = translate(&locale, label_key);
        let replace = target.index.is_some();
        let title = translate(
            &locale,
            if replace {
                "keymap.capture.replace-title"
            } else {
                "keymap.capture.add-title"
            },
        );
        if !self.dialog_focused {
            self.dialog_focused = true;
            crate::view::gpui_compat::focus(window, &self.focus, cx);
        }
        let colors = theme::colors(cx);
        let prompt = translate(&locale, "keymap.capture.prompt").replace("{action}", &action);
        let placeholder = translate(&locale, "keymap.capture.placeholder");
        let shown_draft = !self.draft.is_empty();
        let shown = if shown_draft {
            keystroke_label(&self.draft)
        } else {
            placeholder
        };
        let field = form::text_field_frame(cx).mt(px(12.0)).w_full().child(
            div()
                .text_size(tokens::typography::FONT_BODY)
                .line_height(tokens::typography::LINE_HEIGHT_BODY)
                .text_color(if shown_draft {
                    colors.text_primary
                } else {
                    colors.text_tertiary
                })
                .child(shown),
        );
        let mut cancel_options = ButtonOptions::new(ButtonSize::Sm);
        cancel_options.variant = ButtonVariant::Soft;
        let cancel = button_with(
            "keymap-capture-cancel",
            translate(&locale, "settings.cancel"),
            cancel_options,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.cancel_capture(cx)));
        let mut save_options = ButtonOptions::new(ButtonSize::Sm);
        save_options.variant = ButtonVariant::Outline;
        save_options.primary = true;
        save_options.disabled = !shown_draft;
        let save = button_with(
            "keymap-capture-save",
            translate(&locale, "keymap.capture.save"),
            save_options,
            cx,
        )
        .when(shown_draft, |button| {
            button.on_click(cx.listener(|this, _, _, cx| {
                let draft = this.draft.clone();
                this.apply_keystroke(normalize_keystroke(&draft), cx);
            }))
        });
        let header = dialog_header(
            title,
            cx.listener(|this, _, _, cx| this.cancel_capture(cx)),
            cx,
        );
        let backdrop = dialog_backdrop("keymap-capture-backdrop").on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| this.cancel_capture(cx)),
        );
        let card = dialog_panel("keymap-capture", DialogWidth::Sm, cx)
            .debug_selector(|| "keymap-capture".into())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::capture_key_down))
            .child(header)
            .child(
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_BODY)
                            .line_height(tokens::typography::LINE_HEIGHT_BODY)
                            .text_color(colors.text_primary)
                            .child(prompt),
                    )
                    .child(field),
            )
            .child(dialog_footer().child(cancel).child(save));
        Some(backdrop.child(card).into_any_element())
    }
}
