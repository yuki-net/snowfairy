//! 文字 offset・マウス位置・行の配置の変換。

use gpui::{Bounds, Pixels, Point, point, px, size};
use sf_protocol::document::Document;

use super::{LINE_HEIGHT, LineLayout, byte_for_char};

/// `line` 行の先頭の文字 offset。
pub fn line_start_char(document: &Document, line: usize) -> usize {
    document
        .position_to_char(sf_protocol::document::Position {
            line: line as u32,
            utf16_column: 0,
        })
        .unwrap_or(0)
}

/// マウス位置に最も近い文字 offset。まだ描画していないときは `fallback`。
pub fn index_for_position(
    document: &Document,
    layouts: &[LineLayout],
    bounds: Option<Bounds<Pixels>>,
    fallback: usize,
    position: Point<Pixels>,
) -> usize {
    if document.is_empty() || layouts.is_empty() {
        return 0;
    }
    let Some(bounds) = bounds else {
        return fallback;
    };
    let line_index = if position.y <= bounds.top() {
        0
    } else {
        ((f32::from(position.y - bounds.top()) / LINE_HEIGHT).floor() as usize)
            .min(document.len_lines().saturating_sub(1))
    };
    let Some(layout) = layouts
        .iter()
        .min_by_key(|layout| layout.line_index.abs_diff(line_index))
    else {
        return fallback;
    };
    let byte = layout
        .line
        .closest_index_for_x(position.x - layout.origin.x);
    layout.start_char
        + layout.line.text[..byte.min(layout.line.text.len())]
            .chars()
            .count()
}

/// 文字 offset のカーソル位置。描画範囲の外なら `None`。
pub fn caret_bounds(
    document: &Document,
    layouts: &[LineLayout],
    char_offset: usize,
) -> Option<Bounds<Pixels>> {
    let position = document.char_to_position(char_offset).ok()?;
    let layout = layouts
        .iter()
        .find(|layout| layout.line_index == position.line as usize)?;
    let byte = byte_for_char(
        &layout.line.text,
        char_offset.saturating_sub(layout.start_char),
    );
    let x = layout.line.x_for_index(byte);
    Some(Bounds::new(
        point(layout.origin.x + x, layout.origin.y),
        size(px(2.0), px(LINE_HEIGHT)),
    ))
}
