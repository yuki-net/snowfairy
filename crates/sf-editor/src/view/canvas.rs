use super::*;

pub struct EditorElement {
    pub editor: Entity<Editor>,
}

#[derive(Clone)]
pub struct EditorLineLayout {
    pub line_index: usize,
    pub start_char: usize,
    pub line: ShapedLine,
    pub origin: Point<Pixels>,
}

pub struct EditorPrepaint {
    lines: Vec<EditorLineLayout>,
    search_highlights: Vec<PaintQuad>,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl IntoElement for EditorElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = EditorPrepaint;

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
        let editor = self.editor.read(cx);
        let line_count = editor.session.len_lines().max(1);
        let mut style = Style::default();
        style.size.width = px(editor.content_width()).into();
        style.size.height = px(24.0 * line_count as f32).into();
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
        let editor = self.editor.read(cx);
        let text_style = window.text_style();
        let syntax_theme = theme::syntax::active(cx);
        let mut lines = Vec::new();
        let mut selection = Vec::new();
        let mut search_highlights = Vec::new();
        let line_height = px(24.0);
        let line_count = editor.session.len_lines().max(1);
        let viewport_height = editor.editor_scroll.handle().bounds().size.height;
        let (first_line, last_line) = if viewport_height > px(0.0) {
            let scroll_top = (-editor.editor_scroll.handle().offset().y).max(px(0.0));
            let first = (f32::from(scroll_top) / 24.0).floor().max(0.0) as usize;
            let last = (f32::from(scroll_top + viewport_height) / 24.0)
                .ceil()
                .max(0.0) as usize;
            (
                first.saturating_sub(1).min(line_count),
                last.saturating_add(2).min(line_count),
            )
        } else {
            (0, line_count)
        };
        let mut offset = editor.line_start_char(first_line).unwrap_or(0);
        let cursor = editor.cursor_offset();
        let cursor_line = editor
            .session
            .char_to_position(cursor)
            .map(|position| position.line as usize)
            .unwrap_or(0)
            .min(line_count.saturating_sub(1));
        let selection_color = theme::colors(cx).editor_selection;
        let search_match_color = theme::colors(cx).editor_search_match;

        for line_index in first_line..last_line {
            let raw = editor.session.line(line_index).unwrap_or_default();
            let full_char_len = raw.chars().count();
            let text = raw.trim_end_matches(['\r', '\n']).to_owned();
            let visible_chars = text.chars().count();
            let run = TextRun {
                len: text.len(),
                font: text_style.font(),
                color: syntax_theme.foreground(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let mut runs = Vec::new();
            if let Some(spans) = editor
                .syntax_lines
                .as_ref()
                .and_then(|lines| lines.get(line_index))
            {
                for span in spans.iter() {
                    let start = span.range.start.min(text.len());
                    let end = span.range.end.min(text.len());
                    if start < end {
                        runs.push(TextRun {
                            len: end - start,
                            color: syntax_theme.color(&span.scopes),
                            ..run.clone()
                        });
                    }
                }
            }
            if runs.is_empty() {
                runs.push(run);
            }
            let shaped = window.text_system().shape_line(
                SharedString::from(text.to_owned()),
                px(16.0),
                &runs,
                None,
            );
            let origin = point(bounds.left(), bounds.top() + line_height * line_index);
            push_range_quad(
                &mut selection,
                &shaped,
                origin,
                offset,
                visible_chars,
                &editor.selected_range,
                selection_color,
            );
            for range in &editor.search_matches {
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
            lines.push(EditorLineLayout {
                line_index,
                start_char: offset,
                line: shaped,
                origin,
            });
            offset += full_char_len;
        }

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
                    theme::colors(cx).editor_caret,
                )
            });
        EditorPrepaint {
            lines,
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
        let focus_handle = self.editor.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );
        for highlight in prepaint.search_highlights.drain(..) {
            window.paint_quad(highlight);
        }
        for selection in prepaint.selection.drain(..) {
            window.paint_quad(selection);
        }
        for layout in &prepaint.lines {
            crate::gpui_compat::paint_line(&layout.line, layout.origin, px(24.0), window, cx);
        }
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.clone()
        {
            window.paint_quad(cursor);
        }
        let layouts = prepaint.lines.clone();
        self.editor.update(cx, |editor, _| {
            editor.last_editor_bounds = Some(bounds);
            editor.last_line_layouts = layouts;
        });
    }
}

fn byte_for_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn push_range_quad(
    output: &mut Vec<PaintQuad>,
    shaped: &ShapedLine,
    origin: Point<Pixels>,
    line_start: usize,
    visible_chars: usize,
    range: &Range<usize>,
    color: gpui::Rgba,
) {
    let start = range.start.max(line_start);
    let end = range.end.min(line_start + visible_chars);
    if start >= end {
        return;
    }
    let start_byte = byte_for_char(&shaped.text, start - line_start);
    let end_byte = byte_for_char(&shaped.text, end - line_start);
    let start_x = shaped.x_for_index(start_byte);
    let end_x = shaped.x_for_index(end_byte);
    output.push(fill(
        Bounds::new(
            point(origin.x + start_x, origin.y),
            size((end_x - start_x).max(px(2.0)), px(24.0)),
        ),
        color,
    ));
}

include!("input_handler.rs");
