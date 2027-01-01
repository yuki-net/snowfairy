//! Popup内の検索に使う、IME対応の単一行入力。
use gpui::{Bounds, Context, FocusHandle, Focusable, KeyDownEvent, Pixels, ShapedLine, Window};
use std::ops::Range;

mod input_handler;

pub enum SearchInputEvent {
    Changed(String),
    /// Enter で確定した。`action` を持つ入力欄の操作として使う。
    Submitted(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchInputVariant {
    Default,
    Filled,
    Bare,
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldSize {
    Sm,
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputKind {
    Search(SearchInputVariant),
    Field(TextFieldSize),
}

pub struct SearchInput {
    kind: InputKind,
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
        Self::with_kind(
            placeholder,
            InputKind::Search(SearchInputVariant::Default),
            cx,
        )
    }

    pub fn filled(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self::with_kind(
            placeholder,
            InputKind::Search(SearchInputVariant::Filled),
            cx,
        )
    }

    pub fn bare(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self::with_kind(placeholder, InputKind::Search(SearchInputVariant::Bare), cx)
    }

    pub fn plain(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self::with_kind(
            placeholder,
            InputKind::Search(SearchInputVariant::Plain),
            cx,
        )
    }

    pub fn input(placeholder: &str, size: TextFieldSize, cx: &mut Context<Self>) -> Self {
        Self::with_kind(placeholder, InputKind::Field(size), cx)
    }

    fn with_kind(placeholder: &str, kind: InputKind, cx: &mut Context<Self>) -> Self {
        Self {
            kind,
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
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selection = 0..self.text.len();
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

mod render;
#[cfg(test)]
mod tests;
