//! PanelUi で組み立てた共通ダイアログ。
//!
//! 機能は [`DialogRequest`] を渡してこの Entity を作り、[`DialogResult`] を
//! 購読する。入力欄は `SearchInput` が編集状態を所有し、確定時に要求と同じ
//! `request_id` を持つ結果を 1 回だけ返す。

use std::collections::BTreeMap;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, Render,
    Window, div, prelude::*, px,
};
use sf_protocol::extension_ui::{
    DIALOG_ACTION_CANCEL, DIALOG_ACTION_CONFIRM, DialogOutcome, DialogRequest, DialogResult,
    DialogValues, PanelUi, UiActionEvent, UiNodeId, UiState,
};

use super::{PanelInputKey, PanelUiInputs, panel_ui_with_inputs};
use crate::view::components::{
    SearchInput, SurfaceVariant, TextFieldSize, floating_panel, modal_backdrop,
};
use crate::view::{theme, tokens};

pub struct PanelDialog {
    request: DialogRequest,
    ui: PanelUi,
    ui_state: UiState,
    inputs: BTreeMap<String, Entity<SearchInput>>,
    focus: FocusHandle,
    focused_once: bool,
    finished: bool,
}

impl EventEmitter<DialogResult> for PanelDialog {}

impl Focusable for PanelDialog {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PanelDialog {
    pub fn new(request: DialogRequest, cx: &mut Context<Self>) -> Self {
        let mut inputs = BTreeMap::new();
        for field in &request.fields {
            let placeholder = field.placeholder.clone().unwrap_or_default();
            let input = cx.new(|cx| SearchInput::input(&placeholder, TextFieldSize::Sm, cx));
            if !field.value.is_empty() {
                let value = field.value.clone();
                input.update(cx, |input, cx| input.set_text(value, cx));
            }
            inputs.insert(field.key.clone(), input);
        }
        Self {
            ui: request.panel_ui(),
            ui_state: UiState::new(),
            request,
            inputs,
            focus: cx.focus_handle(),
            focused_once: false,
            finished: false,
        }
    }

    pub fn request(&self) -> &DialogRequest {
        &self.request
    }

    /// 入力欄の現在値を差し替える。IME の編集は `SearchInput` が所有する。
    pub fn set_field_value(&mut self, key: &str, value: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(input) = self.inputs.get(key) {
            input.update(cx, |input, cx| input.set_text(value.into(), cx));
        }
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.finished {
            return;
        }
        let mut values = DialogValues::new();
        for field in &self.request.fields {
            if let Some(input) = self.inputs.get(&field.key) {
                values.insert(field.key.clone(), input.read(cx).text().to_owned());
            }
        }
        self.finish(DialogOutcome::Confirmed(values), cx);
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if !self.finished {
            self.finish(DialogOutcome::Cancelled, cx);
        }
    }

    fn finish(&mut self, outcome: DialogOutcome, cx: &mut Context<Self>) {
        self.finished = true;
        cx.emit(DialogResult {
            request_id: self.request.id.clone(),
            outcome,
        });
        cx.notify();
    }

    fn on_action(&mut self, event: UiActionEvent, cx: &mut Context<Self>) {
        match event.action.as_str() {
            DIALOG_ACTION_CONFIRM => self.confirm(cx),
            DIALOG_ACTION_CANCEL => self.cancel(cx),
            _ => {}
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        // 文字入力は Window::dispatch_keystroke が focused field の input handler
        // へ届ける。ここで止めると文字が入力されない。
        let text_input = !(keystroke.modifiers.control
            || keystroke.modifiers.alt
            || keystroke.modifiers.function
            || keystroke.modifiers.platform)
            && keystroke.key != "enter"
            && keystroke.key != "tab"
            && (keystroke.key_char.is_some() || keystroke.is_ime_in_progress());
        if text_input {
            return;
        }
        if !(keystroke.modifiers.control
            || keystroke.modifiers.alt
            || keystroke.modifiers.shift
            || keystroke.modifiers.platform
            || keystroke.modifiers.function)
        {
            match keystroke.key.as_str() {
                "escape" => self.cancel(cx),
                "enter" => self.confirm(cx),
                _ => {}
            }
        }
        // 文字以外のキーはモーダル内で消費し、背後の Terminal 等へ渡さない。
        cx.stop_propagation();
    }

    fn input_nodes(&self) -> PanelUiInputs {
        let mut nodes = PanelUiInputs::new();
        for field in &self.request.fields {
            if let Some(input) = self.inputs.get(&field.key) {
                nodes.insert(
                    PanelInputKey::node(&UiNodeId::new(self.request.field_node_id(&field.key))),
                    input.clone(),
                );
            }
        }
        nodes
    }
}

impl Render for PanelDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.finished {
            return div().into_any_element();
        }
        if !self.focused_once {
            self.focused_once = true;
            if let Some(input) = self.inputs.values().next() {
                let focus = input.read(cx).focus_handle(cx);
                crate::view::gpui_compat::focus(window, &focus, cx);
            } else {
                crate::view::gpui_compat::focus(window, &self.focus, cx);
            }
        }
        let inputs = self.input_nodes();
        let entity = cx.entity();
        let body = panel_ui_with_inputs(
            &self.ui,
            &self.ui_state,
            &inputs,
            move |event: UiActionEvent, _: &mut Window, cx: &mut gpui::App| {
                entity.update(cx, |dialog, cx| dialog.on_action(event.clone(), cx));
            },
            cx,
        );
        let backdrop = cx.entity();
        let overlay_id = format!("{}.overlay", self.request.node_id());
        let card_id = gpui::ElementId::Name(format!("{}.card", self.request.node_id()).into());
        modal_backdrop()
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                backdrop.update(cx, |dialog, cx| dialog.cancel(cx));
            })
            .child(
                floating_panel(card_id, SurfaceVariant::Popover, cx)
                    .track_focus(&self.focus)
                    .key_context("PanelDialog")
                    .on_key_down(cx.listener(Self::key_down))
                    .w(px(380.0))
                    .max_w(px(520.0))
                    .p(tokens::spacing::XL)
                    .flex()
                    .flex_col()
                    .gap(tokens::spacing::MD)
                    .text_color(theme::colors(cx).text_primary)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(body),
            )
            .debug_selector(move || overlay_id)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
