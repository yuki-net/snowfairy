use super::*;
use sf_ui_kit::components::{
    ButtonOptions, ButtonSize, ButtonVariant, DialogWidth, Popup, PopupPlacement, PopupScope,
    SearchInput, SearchInputEvent, TextFieldSize, button_with, dialog_backdrop, dialog_footer,
    dialog_header_with_icon, dialog_panel, form,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::view::main) enum StatusPopup {
    None,
    Encoding,
    LineEnding,
    GotoLine,
}

impl Shell {
    pub(super) fn toggle_status_popup(&mut self, popup: StatusPopup, cx: &mut Context<Self>) {
        if self.status_popup == popup {
            self.close_status_popups(cx);
            return;
        }
        self.status_popup = popup;
        self.encoding_others_open = false;
        self.encoding_confirm = None;
        self.goto_line_input = None;
        self._goto_line_subscription = None;
        self.shell.header_menu_open = false;
        self.shell.header_menu_section = None;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        self.shell.tool_picker = None;
        self.tab_context = None;
        self.branch_open = false;
        if popup == StatusPopup::GotoLine {
            let (line, column) = self.session.cursor;
            self.goto_line_draft = format!("{line}:{column}");
            let draft = self.goto_line_draft.clone();
            let input = cx.new(|cx| {
                let mut input = SearchInput::input("", TextFieldSize::Body, cx);
                input.set_text(draft, cx);
                input.select_all(cx);
                input
            });
            let subscription = cx.subscribe(&input, |this, _, event, cx| match event {
                SearchInputEvent::Changed(text) => {
                    this.goto_line_draft = text.clone();
                    cx.notify();
                }
                SearchInputEvent::Submitted(_) => this.submit_goto_line(cx),
            });
            self.goto_line_input = Some(input);
            self._goto_line_subscription = Some(subscription);
            self.goto_line_focus_pending = true;
        }
        cx.notify();
    }

    pub(in crate::view::main) fn close_status_popups(&mut self, cx: &mut Context<Self>) {
        if self.status_popup == StatusPopup::None {
            return;
        }
        self.status_popup = StatusPopup::None;
        self.encoding_others_open = false;
        self.goto_line_input = None;
        self._goto_line_subscription = None;
        self.goto_line_focus_pending = false;
        cx.notify();
    }

    pub(super) fn request_encoding_change(&mut self, encoding: &str, cx: &mut Context<Self>) {
        self.encoding_confirm = Some(encoding.to_owned());
        self.status_popup = StatusPopup::None;
        self.encoding_others_open = false;
        cx.notify();
    }

    pub(in crate::view::main) fn close_encoding_confirm(&mut self, cx: &mut Context<Self>) {
        if self.encoding_confirm.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn submit_goto_line(&mut self, cx: &mut Context<Self>) {
        if self.status_popup != StatusPopup::GotoLine {
            return;
        }
        let draft = self.goto_line_draft.clone();
        self.status = draft;
        self.close_status_popups(cx);
    }

    fn status_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        active: bool,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let mut options = ButtonOptions::new(ButtonSize::Xs);
        options.variant = ButtonVariant::Bar;
        options.focused = active;
        button_with(id, label.into(), options, cx)
    }

    pub(super) fn render_cursor_widget(&self, cx: &mut Context<Self>) -> AnyElement {
        let (line, column) = self.session.cursor;
        let active = self.status_popup == StatusPopup::GotoLine;
        self.status_button("footer-position", format!("{line}:{column}"), active, cx)
            .debug_selector(|| "footer-position".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_status_popup(StatusPopup::GotoLine, cx);
            }))
            .into_any_element()
    }

    pub(super) fn render_line_ending_widget(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.status_popup == StatusPopup::LineEnding;
        let trigger = self
            .status_button("footer-line-ending", self.footer_line_ending(), active, cx)
            .debug_selector(|| "footer-line-ending".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_status_popup(StatusPopup::LineEnding, cx);
            }));
        Popup::new(trigger, PopupPlacement::AboveEnd, PopupScope::default())
            .offset_y(px(-4.0))
            .on_dismiss(cx.listener(|this, _: &(), _, cx| this.close_status_popups(cx)))
            .when(active, |popup| {
                popup.content(self.render_line_ending_menu(cx))
            })
            .into_any_element()
    }

    pub(super) fn render_encoding_widget(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.status_popup == StatusPopup::Encoding;
        let trigger = self
            .status_button("footer-encoding", self.footer_encoding(), active, cx)
            .debug_selector(|| "footer-encoding".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_status_popup(StatusPopup::Encoding, cx);
            }));
        Popup::new(trigger, PopupPlacement::AboveEnd, PopupScope::default())
            .offset_y(px(-4.0))
            .on_dismiss(cx.listener(|this, _: &(), _, cx| this.close_status_popups(cx)))
            .when(active, |popup| popup.content(self.render_encoding_menu(cx)))
            .into_any_element()
    }

    pub(in crate::view::main) fn render_status_overlays(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut overlays = Vec::new();
        if self.status_popup == StatusPopup::GotoLine
            && let Some(input) = self.goto_line_input.clone()
        {
            if self.goto_line_focus_pending {
                self.goto_line_focus_pending = false;
                let focus = input.read(cx).focus_handle(cx);
                sf_ui_kit::gpui_compat::focus(window, &focus, cx);
            }
            let colors = theme::colors(cx);
            let header = dialog_header_with_icon(
                self.t("editor.status.goto-title"),
                Some(IconName::AppWindow),
                cx.listener(|this, _, _, cx| this.close_status_popups(cx)),
                cx,
            );
            let mut ok_options = ButtonOptions::new(ButtonSize::Sm);
            ok_options.variant = ButtonVariant::Outline;
            ok_options.primary = true;
            let ok = button_with(
                "goto-line-ok",
                self.t("editor.status.button-ok"),
                ok_options,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.submit_goto_line(cx)));
            let mut cancel_options = ButtonOptions::new(ButtonSize::Sm);
            cancel_options.variant = ButtonVariant::Soft;
            let cancel = button_with(
                "goto-line-cancel",
                self.t("editor.status.button-cancel"),
                cancel_options,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.close_status_popups(cx)));
            let body = div()
                .flex()
                .items_center()
                .gap(tokens::spacing::SM)
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(tokens::typography::FONT_BODY)
                        .line_height(tokens::typography::LINE_HEIGHT_BODY)
                        .text_color(colors.text_primary)
                        .child(self.t("editor.status.goto-label")),
                )
                .child(
                    form::text_field_frame(cx)
                        .flex_1()
                        .min_w(px(200.0))
                        .child(input),
                );
            let card = dialog_panel("goto-line-dialog", DialogWidth::Fit, cx)
                .debug_selector(|| "goto-line-dialog".into())
                .min_w(px(320.0))
                .child(header)
                .child(body)
                .child(dialog_footer().child(ok).child(cancel));
            overlays.push(
                dialog_backdrop("goto-line-backdrop")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.close_status_popups(cx)),
                    )
                    .child(card)
                    .into_any_element(),
            );
        }
        if let Some(encoding) = self.encoding_confirm.clone() {
            let file_name = if self.session.display_name().is_empty() {
                "Untitled".to_owned()
            } else {
                self.session.display_name()
            };
            let fill = |key: &str| {
                self.t(key)
                    .replace("{encoding}", &encoding)
                    .replace("{file}", &file_name)
            };
            let title = format!(
                "{file_name}: {}",
                self.t("editor.status.confirm-title")
                    .replace("{encoding}", &encoding)
                    .replace("{file}", &file_name)
            );
            let colors = theme::colors(cx);
            let header = dialog_header_with_icon(
                title,
                Some(IconName::AppWindow),
                cx.listener(|this, _, _, cx| this.close_encoding_confirm(cx)),
                cx,
            );
            let button_with_icon =
                |id: &'static str, label: String, icon: bool, cx: &mut Context<Self>| {
                    let mut options = ButtonOptions::new(ButtonSize::Sm);
                    options.variant = ButtonVariant::Soft;
                    options.gap = icon.then_some(tokens::spacing::XS);
                    let content = div()
                        .flex()
                        .items_center()
                        .gap(tokens::spacing::XS)
                        .when(icon, |row| {
                            row.child(
                                Icon::new(IconName::Problems)
                                    .size(px(14.0))
                                    .color(colors.text_primary),
                            )
                        })
                        .child(label);
                    button_with(id, content, options, cx)
                };
            let reload = button_with_icon(
                "encoding-reload",
                self.t("editor.status.button-reload"),
                true,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.close_encoding_confirm(cx)));
            let convert = button_with_icon(
                "encoding-convert",
                self.t("editor.status.button-convert"),
                true,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.close_encoding_confirm(cx)));
            let mut cancel_options = ButtonOptions::new(ButtonSize::Sm);
            cancel_options.variant = ButtonVariant::Outline;
            cancel_options.primary = true;
            let cancel = button_with(
                "encoding-cancel",
                self.t("editor.status.button-cancel"),
                cancel_options,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.close_encoding_confirm(cx)));
            let paragraph = |key: &str, cx: &App| {
                div()
                    .text_size(tokens::typography::FONT_BODY)
                    .line_height(tokens::typography::LINE_HEIGHT_BODY)
                    .text_color(theme::colors(cx).text_primary)
                    .child(fill(key))
            };
            let body = div()
                .flex()
                .items_start()
                .gap(tokens::spacing::MD)
                .child(
                    Icon::new(IconName::HelpCircle)
                        .size(px(36.0))
                        .color(colors.text_primary),
                )
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap(tokens::spacing::SM)
                        .child(paragraph("editor.status.confirm-message", cx))
                        .child(paragraph("editor.status.confirm-option-reload", cx))
                        .child(paragraph("editor.status.confirm-option-convert", cx)),
                );
            let card = dialog_panel("encoding-confirm-dialog", DialogWidth::Fit, cx)
                .debug_selector(|| "encoding-confirm-dialog".into())
                .min_w(px(360.0))
                .child(header)
                .child(body)
                .child(dialog_footer().child(reload).child(convert).child(cancel));
            overlays.push(
                dialog_backdrop("encoding-confirm-backdrop")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.close_encoding_confirm(cx)),
                    )
                    .child(card)
                    .into_any_element(),
            );
        }
        overlays
    }
}
