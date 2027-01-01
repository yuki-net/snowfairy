use super::*;
use gpui::{Context, EntityInputHandler, Point, UTF16Selection, Window, point};

impl EntityInputHandler for SearchInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let bytes = byte_index(&self.text, range.start)..byte_index(&self.text, range.end);
        *actual = Some(utf16_index(&self.text, bytes.start)..utf16_index(&self.text, bytes.end));
        Some(self.text[bytes].to_owned())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: utf16_index(&self.text, self.selection.start)
                ..utf16_index(&self.text, self.selection.end),
            reversed: false,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|range| utf16_index(&self.text, range.start)..utf16_index(&self.text, range.end))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bytes = range
            .map(|range| byte_index(&self.text, range.start)..byte_index(&self.text, range.end))
            .or(self.marked.clone())
            .unwrap_or(self.selection.clone());
        self.replace(bytes, text, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bytes = range
            .map(|range| byte_index(&self.text, range.start)..byte_index(&self.text, range.end))
            .or(self.marked.clone())
            .unwrap_or(self.selection.clone());
        let start = bytes.start;
        let text = text.replace(['\r', '\n'], " ");
        self.replace(bytes, &text, cx);
        self.marked = (!text.is_empty()).then_some(start..start + text.len());
        if let Some(range) = selection {
            self.selection =
                start + byte_index(&text, range.start)..start + byte_index(&text, range.end);
        }
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        Some(Bounds::from_corners(
            point(
                bounds.left() + line.x_for_index(byte_index(&self.text, range.start)),
                bounds.top(),
            ),
            point(
                bounds.left() + line.x_for_index(byte_index(&self.text, range.end)),
                bounds.bottom(),
            ),
        ))
    }
    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(utf16_index(
            &self.text,
            self.line
                .as_ref()?
                .closest_index_for_x(position.x - self.bounds?.left())
                .min(self.text.len()),
        ))
    }
}
