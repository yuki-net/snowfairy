//! Popup内の検索に使う、IME対応の単一行入力。
use super::{Icon, IconName};
use crate::view::theme;
use crate::view::tokens;
use gpui::{
    Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, Pixels, Point, Render, ShapedLine, UTF16Selection, Window, canvas,
    div, fill, point, prelude::*, px, size,
};
use std::ops::Range;

mod input_handler;

pub enum SearchInputEvent {
    Changed(String),
    /// Enter で確定した。`action` を持つ入力欄の操作として使う。
    Submitted(String),
}

pub struct SearchInput {
    /// 検索欄としての枠・余白・アイコンを持つか。行の中へ直接置く入力欄では外す。
    chrome: bool,
    text: String,
    placeholder: String,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    focus: FocusHandle,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
}
impl gpui::EventEmitter<SearchInputEvent> for SearchInput {}
impl Focusable for SearchInput {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

fn byte_index(text: &str, utf16: usize) -> usize {
    let mut offset = 0;
    for (index, ch) in text.char_indices() {
        if offset + ch.len_utf16() > utf16 {
            return index;
        }
        offset += ch.len_utf16();
    }
    text.len()
}
fn utf16_index(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

impl SearchInput {
    pub fn new(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self::with_chrome(placeholder, true, cx)
    }

    /// 枠も余白もアイコンも持たない入力欄。呼び出し側が枠を描く。
    pub fn plain(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self::with_chrome(placeholder, false, cx)
    }

    fn with_chrome(placeholder: &str, chrome: bool, cx: &mut Context<Self>) -> Self {
        Self {
            chrome,
            text: String::new(),
            placeholder: placeholder.into(),
            selection: 0..0,
            marked: None,
            focus: cx.focus_handle(),
            line: None,
            bounds: None,
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.text = text;
        self.selection = self.text.len()..self.text.len();
        self.marked = None;
        cx.emit(SearchInputEvent::Changed(self.text.clone()));
        cx.notify();
    }
    pub fn set_placeholder(&mut self, placeholder: String, cx: &mut Context<Self>) {
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            cx.notify();
        }
    }
    fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        let text = text.replace(['\r', '\n'], " ");
        self.text.replace_range(range.clone(), &text);
        let end = range.start + text.len();
        self.selection = end..end;
        self.marked = None;
        cx.emit(SearchInputEvent::Changed(self.text.clone()));
        cx.notify();
    }
    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let command = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let key = event.keystroke.key.as_str();
        match (command, key) {
            (false, "enter") => {
                cx.emit(SearchInputEvent::Submitted(self.text.clone()));
            }
            (true, "a") => self.selection = 0..self.text.len(),
            (true, "c") | (true, "x") => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                    self.text[self.selection.clone()].to_owned(),
                ));
                if key == "x" {
                    self.replace(self.selection.clone(), "", cx);
                }
            }
            (true, "v") => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(self.selection.clone(), &text, cx);
                }
            }
            (false, "backspace") => {
                let range = if self.selection.is_empty() {
                    self.text[..self.selection.start]
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index)..self.selection.end
                } else {
                    self.selection.clone()
                };
                self.replace(range, "", cx);
            }
            (false, "delete") => {
                let range = if self.selection.is_empty() {
                    self.selection.start
                        ..self.selection.end
                            + self.text[self.selection.end..]
                                .chars()
                                .next()
                                .map_or(0, char::len_utf8)
                } else {
                    self.selection.clone()
                };
                self.replace(range, "", cx);
            }
            (false, "left") => {
                let cursor = if self.selection.is_empty() {
                    self.text[..self.selection.start]
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index)
                } else {
                    self.selection.start
                };
                self.selection = cursor..cursor;
            }
            (false, "right") => {
                let cursor = if self.selection.is_empty() {
                    self.selection.end
                        + self.text[self.selection.end..]
                            .chars()
                            .next()
                            .map_or(0, char::len_utf8)
                } else {
                    self.selection.end
                };
                self.selection = cursor..cursor;
            }
            (false, "home") => self.selection = 0..0,
            (false, "end") => self.selection = self.text.len()..self.text.len(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for SearchInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input = cx.entity();
        let paint_input = input.clone();
        let focused = self.focus.is_focused(window);
        div()
            .id("search-input")
            .track_focus(&self.focus)
            .w_full()
            .when(self.chrome, |input| {
                input
                    .h(px(36.))
                    .px(tokens::spacing::SM)
                    .rounded(tokens::radius::CONTROL)
                    .border_1()
                    .border_color(if focused {
                        theme::colors(cx).focus_outline
                    } else {
                        theme::colors(cx).border_floating
                    })
            })
            .when(!self.chrome, |input| input.h(tokens::size::INLINE_HEIGHT))
            .flex()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    crate::view::gpui_compat::focus(window, &this.focus, cx);
                    let index = this.line.as_ref().zip(this.bounds).map_or(
                        this.text.len(),
                        |(line, bounds)| {
                            line.closest_index_for_x(event.position.x - bounds.left())
                                .min(this.text.len())
                        },
                    );
                    this.selection = index..index;
                    cx.notify();
                }),
            )
            .when(self.chrome, |input| {
                input.child(Icon::new(IconName::Search))
            })
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let input = input.read(cx);
                        let text: gpui::SharedString = if input.text.is_empty() {
                            input.placeholder.clone().into()
                        } else {
                            input.text.clone().into()
                        };
                        let mut style = window.text_style();
                        style.color = if input.text.is_empty() {
                            theme::colors(cx).text_tertiary.into()
                        } else {
                            theme::colors(cx).text_primary.into()
                        };
                        let line = window.text_system().shape_line(
                            text.clone(),
                            px(13.),
                            &[style.to_run(text.len())],
                            None,
                        );
                        (line, bounds)
                    },
                    move |_, (line, bounds), window, cx| {
                        let (focus, selection, empty) = paint_input.update(cx, |input, _| {
                            input.line = Some(line.clone());
                            input.bounds = Some(bounds);
                            (
                                input.focus.clone(),
                                input.selection.clone(),
                                input.text.is_empty(),
                            )
                        });
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, paint_input.clone()),
                            cx,
                        );
                        if focus.is_focused(window) && !selection.is_empty() {
                            window.paint_quad(fill(
                                Bounds::new(
                                    bounds.origin
                                        + point(line.x_for_index(selection.start), px(0.)),
                                    size(
                                        line.x_for_index(selection.end)
                                            - line.x_for_index(selection.start),
                                        px(22.),
                                    ),
                                ),
                                theme::colors(cx).selection_editor,
                            ));
                        }
                        crate::view::gpui_compat::paint_line(
                            &line,
                            bounds.origin,
                            px(22.),
                            window,
                            cx,
                        );
                        if focus.is_focused(window) {
                            let x = if empty {
                                px(0.)
                            } else {
                                line.x_for_index(selection.end)
                            };
                            window.paint_quad(fill(
                                Bounds::new(
                                    bounds.origin + point(x, px(3.)),
                                    size(px(1.), px(16.)),
                                ),
                                theme::colors(cx).text_primary,
                            ));
                        }
                    },
                )
                .flex_1()
                .h(px(22.)),
            )
    }
}

#[cfg(test)]
mod tests;
