//! テキスト編集の canvas。文書の行を shape し、選択・検索一致・カーソルを描く。
//!
//! 状態を持たず、`TextSurfaceSource` を実装する Entity から読む。IME と Host 同期は
//! 利用側（Feature）が持つ。

use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle,
    GlobalElementId, IntoElement, LayoutId, PaintQuad, Pixels, Point, ShapedLine, SharedString,
    Style, TextRun, Window, fill, font, point, px, size,
};
use sf_protocol::document::Document;
use std::ops::Range;
use syntect::parsing::Scope;

use crate::view::components::ScrollState;
use crate::view::theme;

mod position;
mod quads;

pub use position::{caret_bounds, index_for_position, line_start_char};
pub use quads::byte_for_char;
use quads::push_range_quad;

/// 1 行の描画結果。マウス位置の変換と IME の位置計算に使う。
#[derive(Clone)]
pub struct LineLayout {
    pub line_index: usize,
    pub start_char: usize,
    pub line: ShapedLine,
    pub origin: Point<Pixels>,
}

/// `TextSurface` が読む編集領域の状態。
pub trait TextSurfaceSource: EntityInputHandler + Sized + 'static {
    fn document(&self) -> &Document;
    fn selected_range(&self) -> &Range<usize>;
    fn cursor_offset(&self) -> usize;
    fn content_width(&self) -> f32;
    fn search_matches(&self) -> &[Range<usize>];
    /// `line_index` 行の構文色の区間（行内の UTF-8 byte 範囲とスコープ）を順に渡す。
    fn for_each_syntax_span(
        &self,
        line_index: usize,
        visit: &mut dyn FnMut(&Range<usize>, &[Scope]),
    );
    fn scroll(&self) -> &ScrollState;
    fn surface_focus(&self) -> &FocusHandle;
    /// 描画した範囲と行の配置を受け取る。マウス位置の変換に使う。
    fn record_layout(&mut self, bounds: Bounds<Pixels>, lines: Vec<LineLayout>);
}

pub const LINE_HEIGHT: f32 = 18.0;
pub const FONT_SIZE: f32 = 12.0;
pub const GUTTER_WIDTH: f32 = 56.0;
const GUTTER_PADDING_RIGHT: f32 = 8.0;

pub struct TextSurface<S: TextSurfaceSource> {
    pub source: Entity<S>,
}

pub struct Prepaint {
    lines: Vec<LineLayout>,
    line_numbers: Vec<ShapedLine>,
    current_line_highlight: Option<PaintQuad>,
    search_highlights: Vec<PaintQuad>,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl<S: TextSurfaceSource> IntoElement for TextSurface<S> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<S: TextSurfaceSource> Element for TextSurface<S> {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let editor = self.source.read(cx);
        let line_count = editor.document().len_lines().max(1);
        let mut style = Style::default();
        style.size.width = px(editor.content_width() + GUTTER_WIDTH).into();
        style.size.height = px(LINE_HEIGHT * line_count as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let editor = self.source.read(cx);
        let syntax_theme = theme::syntax::active(cx);
        let colors = theme::colors(cx);
        let focused = editor.surface_focus().is_focused(window);
        let mono_font = font(crate::model::bundled_font::FAMILY);
        let mut lines = Vec::new();
        let mut line_numbers = Vec::new();
        let mut selection = Vec::new();
        let mut search_highlights = Vec::new();
        let line_height = px(LINE_HEIGHT);
        let font_size = px(FONT_SIZE);
        let line_count = editor.document().len_lines().max(1);
        let viewport_height = editor.scroll().handle().bounds().size.height;
        let (first_line, last_line) = if viewport_height > px(0.0) {
            let scroll_top = (-editor.scroll().handle().offset().y).max(px(0.0));
            let first = (f32::from(scroll_top) / LINE_HEIGHT).floor().max(0.0) as usize;
            let last = (f32::from(scroll_top + viewport_height) / LINE_HEIGHT)
                .ceil()
                .max(0.0) as usize;
            (
                first.saturating_sub(1).min(line_count),
                last.saturating_add(2).min(line_count),
            )
        } else {
            (0, line_count)
        };
        let mut offset = line_start_char(editor.document(), first_line);
        let cursor = editor.cursor_offset();
        let cursor_line = editor
            .document()
            .char_to_position(cursor)
            .map(|position| position.line as usize)
            .unwrap_or(0)
            .min(line_count.saturating_sub(1));
        let selection_color = colors.selection_editor;
        let search_match_color = colors.selection_search;

        for line_index in first_line..last_line {
            let raw = editor.document().line(line_index).unwrap_or_default();
            let full_char_len = raw.chars().count();
            let text = raw.trim_end_matches(['\r', '\n']).to_owned();
            let visible_chars = text.chars().count();
            let run = TextRun {
                len: text.len(),
                font: mono_font.clone(),
                color: syntax_theme.foreground(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let mut runs = Vec::new();
            editor.for_each_syntax_span(line_index, &mut |range, scopes| {
                let start = range.start.min(text.len());
                let end = range.end.min(text.len());
                if start < end {
                    runs.push(TextRun {
                        len: end - start,
                        color: syntax_theme.color(scopes),
                        ..run.clone()
                    });
                }
            });
            if runs.is_empty() {
                runs.push(run);
            }
            let shaped = window.text_system().shape_line(
                SharedString::from(text.to_owned()),
                font_size,
                &runs,
                None,
            );
            let origin = point(
                bounds.left() + px(GUTTER_WIDTH),
                bounds.top() + line_height * line_index,
            );
            push_range_quad(
                &mut selection,
                &shaped,
                origin,
                offset,
                visible_chars,
                editor.selected_range(),
                selection_color,
            );
            for range in editor.search_matches() {
                push_range_quad(
                    &mut search_highlights,
                    &shaped,
                    origin,
                    offset,
                    visible_chars,
                    range,
                    search_match_color,
                );
            }
            let number_text = SharedString::from((line_index + 1).to_string());
            let number_color = if line_index == cursor_line {
                colors.text_secondary
            } else {
                colors.text_tertiary
            };
            let number_run = TextRun {
                len: number_text.len(),
                font: mono_font.clone(),
                color: number_color.into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let number_line = window.text_system().shape_line(
                number_text.clone(),
                font_size,
                &[number_run],
                None,
            );
            line_numbers.push(number_line);
            lines.push(LineLayout {
                line_index,
                start_char: offset,
                line: shaped,
                origin,
            });
            offset += full_char_len;
        }

        let current_line_highlight =
            (cursor_line >= first_line && cursor_line < last_line).then(|| {
                fill(
                    Bounds::new(
                        point(bounds.left(), bounds.top() + line_height * cursor_line),
                        size(bounds.size.width, line_height),
                    ),
                    if focused {
                        colors.accent_subtle
                    } else {
                        colors.selection_row
                    },
                )
            });
        let cursor = lines
            .iter()
            .find(|layout| layout.line_index == cursor_line)
            .map(|layout| {
                let cursor_line_start = layout.start_char;
                let cursor_byte =
                    byte_for_char(&layout.line.text, cursor.saturating_sub(cursor_line_start));
                let cursor_x = layout.line.x_for_index(cursor_byte);
                fill(
                    Bounds::new(
                        point(layout.origin.x + cursor_x, layout.origin.y),
                        size(px(2.0), line_height),
                    ),
                    colors.accent_base,
                )
            });
        Prepaint {
            lines,
            line_numbers,
            current_line_highlight,
            search_highlights,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.source.read(cx).surface_focus().clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.source.clone()),
            cx,
        );
        if let Some(highlight) = prepaint.current_line_highlight.take() {
            window.paint_quad(highlight);
        }
        for highlight in prepaint.search_highlights.drain(..) {
            window.paint_quad(highlight);
        }
        for selection in prepaint.selection.drain(..) {
            window.paint_quad(selection);
        }
        let line_height = px(LINE_HEIGHT);
        for (number, layout) in prepaint.line_numbers.iter().zip(prepaint.lines.iter()) {
            let x = bounds.left() + px(GUTTER_WIDTH) - px(GUTTER_PADDING_RIGHT) - number.width;
            crate::view::gpui_compat::paint_line(
                number,
                point(x, layout.origin.y),
                line_height,
                window,
                cx,
            );
        }
        for layout in &prepaint.lines {
            crate::view::gpui_compat::paint_line(
                &layout.line,
                layout.origin,
                line_height,
                window,
                cx,
            );
        }
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.clone()
        {
            window.paint_quad(cursor);
        }
        let layouts = prepaint.lines.clone();
        self.source
            .update(cx, |editor, _| editor.record_layout(bounds, layouts));
    }
}
