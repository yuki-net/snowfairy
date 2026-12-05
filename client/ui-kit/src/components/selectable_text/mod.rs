//! 独自描画した複数行テキストの範囲選択とコピー。
//!
//! 段落（`\n` 区切り）・折り返し・複数の `TextRun` を 1 つのバイト範囲で扱う。
//! 別インスタンスをまたぐ選択は扱わない。

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    App, AvailableSpace, Bounds, Context, CursorStyle, DispatchPhase, Element, ElementId, Entity,
    FocusHandle, Focusable, GlobalElementId, InspectorElementId, IntoElement, KeyDownEvent,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render,
    SharedString, Size, Style, TextAlign, TextRun, TextStyle, Window, WrappedLine, div, fill,
    point, prelude::*, px,
};

use crate::theme;

/// 選択可能テキストのイベント。
pub enum SelectableTextEvent {
    /// 右クリックされた。呼び出し側がこの位置にメニューを開く。
    ContextMenuRequested { position: Point<Pixels> },
}

/// 測定結果。選択範囲とマウス座標の変換に使う。
struct ShapedText {
    lines: Vec<WrappedLine>,
    line_height: Pixels,
    wrap_width: Option<Pixels>,
    /// 測定時のテキストスタイル。同じ幅でもサイズや太さが変われば測り直す。
    text_style: TextStyle,
    size: Size<Pixels>,
    bounds: Option<Bounds<Pixels>>,
}

/// 左クリック・ドラッグで範囲選択し、ショートカットでコピーできる読み取り専用テキスト。
pub struct SelectableText {
    text: SharedString,
    runs: Option<Vec<TextRun>>,
    selection: Range<usize>,
    /// ドラッグと Shift 拡張の基準。空でない選択では常に選択範囲の端点。
    anchor: usize,
    dragging: bool,
    focus: FocusHandle,
    shaped: Rc<RefCell<Option<ShapedText>>>,
}

impl gpui::EventEmitter<SelectableTextEvent> for SelectableText {}

impl Focusable for SelectableText {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SelectableText {
    /// `runs` はテキスト全体に対するバイト長の並び。`None` なら周囲のテキストスタイルで 1 ランにする。
    pub fn new(
        text: impl Into<SharedString>,
        runs: Option<Vec<TextRun>>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            text: text.into(),
            runs,
            selection: 0..0,
            anchor: 0,
            dragging: false,
            focus: cx.focus_handle(),
            shaped: Rc::new(RefCell::new(None)),
        }
    }

    /// 表示内容を差し替える。測定結果と選択は破棄する。
    pub fn set_text(
        &mut self,
        text: impl Into<SharedString>,
        runs: Option<Vec<TextRun>>,
        cx: &mut Context<Self>,
    ) {
        self.text = text.into();
        self.runs = runs;
        self.selection = 0..0;
        self.anchor = 0;
        self.dragging = false;
        *self.shaped.borrow_mut() = None;
        cx.notify();
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.clone()]
    }

    /// 選択範囲をクリップボードへ書き込む。選択が空なら何もしない。
    pub fn copy_selection(&mut self, cx: &mut Context<Self>) -> bool {
        if self.selection.is_empty() {
            return false;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
            self.selected_text().to_owned(),
        ));
        true
    }

    fn select_to(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selection = self.anchor.min(index)..self.anchor.max(index);
        cx.notify();
    }

    fn index_for_position(&self, position: Point<Pixels>) -> usize {
        self.shaped.borrow().as_ref().map_or(0, |shaped| {
            shaped.index_for_position(position, self.text.len())
        })
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        crate::gpui_compat::focus(window, &self.focus, cx);
        let index = self.index_for_position(event.position);
        self.dragging = true;
        let range = match event.click_count {
            2 => Some(word_range(&self.text, index)),
            3 => Some(paragraph_range(&self.text, index)),
            _ => None,
        };
        if let Some(range) = range {
            self.anchor = range.start;
            self.selection = range;
        } else if event.modifiers.shift {
            self.select_to(index, cx);
        } else {
            self.anchor = index;
            self.selection = index..index;
        }
        cx.notify();
    }

    /// ドラッグ中の移動。要素の外へ出た移動も受け取れるよう、window の listener から呼ぶ。
    fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.dragging {
            self.select_to(self.index_for_position(position), cx);
        }
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.dragging = false;
    }

    fn context_menu(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(SelectableTextEvent::ContextMenuRequested {
            position: event.position,
        });
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let command = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        if command && event.keystroke.key == "c" && self.copy_selection(cx) {
            cx.stop_propagation();
        }
    }
}

impl Render for SelectableText {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::context_menu))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_key_down(cx.listener(Self::key_down))
            .child(SelectableTextElement {
                entity: cx.entity(),
                shaped: self.shaped.clone(),
            })
    }
}

/// `SelectableText` の内容をレイアウトし、選択範囲を描画する。
struct SelectableTextElement {
    entity: Entity<SelectableText>,
    shaped: Rc<RefCell<Option<ShapedText>>>,
}

impl IntoElement for SelectableTextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SelectableTextElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = text_style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let shaped = self.shaped.clone();
        let selectable = self.entity.read(cx);
        let text = selectable.text.clone();
        let runs = selectable
            .runs
            .clone()
            .unwrap_or_else(|| vec![text_style.to_run(text.len())]);
        let layout_id = window.request_measured_layout(
            Style::default(),
            move |known_dimensions, available_space, window, _| {
                let wrap_width = known_dimensions.width.or(match available_space.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                });
                if let Some(cached) = shaped.borrow().as_ref()
                    && cached.wrap_width == wrap_width
                    && cached.text_style == text_style
                {
                    return cached.size;
                }
                let lines = match window.text_system().shape_text(
                    text.clone(),
                    font_size,
                    &runs,
                    wrap_width,
                    None,
                ) {
                    Ok(lines) => lines.into_iter().collect::<Vec<_>>(),
                    Err(error) => {
                        tracing::warn!(%error, "選択可能テキストのシェイプに失敗しました");
                        Vec::new()
                    }
                };
                let mut size: Size<Pixels> = Size::default();
                for line in &lines {
                    let line_size = line.size(line_height);
                    size.height += line_size.height;
                    size.width = size.width.max(line_size.width).ceil();
                }
                *shaped.borrow_mut() = Some(ShapedText {
                    lines,
                    line_height,
                    wrap_width,
                    text_style: text_style.clone(),
                    size,
                    bounds: None,
                });
                size
            },
        );
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        if let Some(shaped) = self.shaped.borrow_mut().as_mut() {
            shaped.bounds = Some(bounds);
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // 要素の外へ出たドラッグ移動も受けるため、window の listener を毎フレーム登録する。
        let entity = self.entity.downgrade();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble
                && let Some(entity) = entity.upgrade()
            {
                entity.update(cx, |selectable, cx| selectable.drag_to(event.position, cx));
            }
        });
        let selection = self.entity.read(cx).selection.clone();
        let shaped = self.shaped.borrow();
        let Some(shaped) = shaped.as_ref() else {
            return;
        };
        let highlight = theme::colors(cx).editor_selection;
        for quad in shaped.selection_bounds(&selection) {
            window.paint_quad(fill(quad, highlight));
        }
        let mut origin = bounds.origin;
        for line in &shaped.lines {
            if let Err(error) = line.paint(
                origin,
                shaped.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            ) {
                tracing::warn!(%error, "選択可能テキストの描画に失敗しました");
                return;
            }
            origin.y += line.size(shaped.line_height).height;
        }
    }
}

impl ShapedText {
    /// マウス座標を、テキスト全体のバイト位置へ変換する。
    fn index_for_position(&self, position: Point<Pixels>, text_len: usize) -> usize {
        let Some(bounds) = self.bounds else {
            return 0;
        };
        let last = self.lines.len().saturating_sub(1);
        let mut line_origin = bounds.origin;
        let mut line_start = 0;
        for (paragraph, line) in self.lines.iter().enumerate() {
            let height = line.size(self.line_height).height;
            if paragraph < last && position.y >= line_origin.y + height {
                line_origin.y += height;
                line_start += line.len() + 1;
                continue;
            }
            // 段落の下端ちょうどは最終可視行として扱う。可視行の範囲外の y を渡すと
            // `closest_index_for_position` が段落先頭を返すため、範囲内へ収める。
            let offset = position - line_origin;
            let last_line_top = self.line_height * line.wrap_boundaries().len() as f32;
            let offset = point(offset.x, offset.y.max(px(0.)).min(last_line_top));
            let index = match line.closest_index_for_position(offset, self.line_height) {
                Ok(index) | Err(index) => index,
            };
            return (line_start + index).min(text_len);
        }
        text_len
    }

    /// 選択範囲を、可視行ごとの背景矩形へ変換する。
    fn selection_bounds(&self, selection: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let Some(bounds) = self.bounds else {
            return Vec::new();
        };
        let mut output = Vec::new();
        let mut line_origin = bounds.origin;
        let mut line_start = 0;
        for line in &self.lines {
            let line_end = line_start + line.len();
            let start = selection.start.max(line_start);
            let end = selection.end.min(line_end);
            if start < end {
                push_line_bounds(
                    &mut output,
                    line,
                    self.line_height,
                    line_origin,
                    start - line_start,
                    end - line_start,
                );
            }
            line_origin.y += line.size(self.line_height).height;
            line_start = line_end + 1;
        }
        output
    }
}

/// 段落内の `start..end` を、折り返しで分割した可視行ごとの矩形にする。
fn push_line_bounds(
    output: &mut Vec<Bounds<Pixels>>,
    line: &WrappedLine,
    line_height: Pixels,
    origin: Point<Pixels>,
    start: usize,
    end: usize,
) {
    let unwrapped = &line.unwrapped_layout;
    let mut line_start = 0;
    for (visual, boundary) in line
        .wrap_boundaries()
        .iter()
        .map(|boundary| line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index)
        .chain([line.len()])
        .enumerate()
    {
        let left = start.max(line_start);
        let right = end.min(boundary);
        if left < right {
            let offset = unwrapped.x_for_index(line_start);
            let left = unwrapped.x_for_index(left) - offset;
            let right = unwrapped.x_for_index(right) - offset;
            output.push(Bounds::new(
                origin + point(left, line_height * visual as f32),
                gpui::size(right - left, line_height),
            ));
        }
        line_start = boundary;
    }
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// ダブルクリックの対象。英数字と `_` の連続を 1 語、それ以外は同じ種類の文字の連続を 1 語にする。
/// 区切り文字が無い CJK の文は連続全体が 1 語になる。
fn word_range(text: &str, index: usize) -> Range<usize> {
    let word = text[index..]
        .chars()
        .next()
        .or_else(|| text[..index].chars().next_back())
        .is_some_and(is_word);
    let start = text[..index]
        .char_indices()
        .rev()
        .take_while(|(_, ch)| is_word(*ch) == word)
        .last()
        .map_or(index, |(start, _)| start);
    let end = text[index..]
        .char_indices()
        .take_while(|(_, ch)| is_word(*ch) == word)
        .last()
        .map_or(index, |(start, ch)| index + start + ch.len_utf8());
    start..end
}

/// トリプルクリックの対象。`\n` 区切りの段落全体。
fn paragraph_range(text: &str, index: usize) -> Range<usize> {
    let start = text[..index].rfind('\n').map_or(0, |newline| newline + 1);
    let end = text[index..]
        .find('\n')
        .map_or(text.len(), |newline| index + newline);
    start..end
}

#[cfg(test)]
mod tests;
