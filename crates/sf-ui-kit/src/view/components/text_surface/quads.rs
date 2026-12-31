use gpui::{Bounds, PaintQuad, Pixels, Point, ShapedLine, fill, point, px, size};
use std::ops::Range;

use super::LINE_HEIGHT;

pub fn byte_for_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

pub(super) fn push_range_quad(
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
            size((end_x - start_x).max(px(2.0)), px(LINE_HEIGHT)),
        ),
        color,
    ));
}
