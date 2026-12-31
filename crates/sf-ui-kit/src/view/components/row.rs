//! 一覧行の寸法と選択・フォーカス表現。ツリー・設定ナビ・候補などで共有する。

use gpui::{App, Div, ElementId, Pixels, Stateful, div, prelude::*, px};

use super::control::{ControlState, ControlVariant, paint_control, visual_state};
use crate::view::tokens;

/// 一覧行の種類。字面・インデント幅・高さは行の種類ごとに決まる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListRowSize {
    Tree,
    Nav,
}

impl ListRowSize {
    fn height(self) -> Pixels {
        match self {
            Self::Tree => tokens::size::COMPACT_ROW_HEIGHT,
            Self::Nav => tokens::size::NAV_ROW_HEIGHT,
        }
    }

    fn indent(self) -> Pixels {
        match self {
            Self::Tree => tokens::size::TREE_INDENT,
            Self::Nav => tokens::size::NAV_INDENT,
        }
    }
}

/// 行の左端からラベルまでの基準余白。Rust の行と同じ 6px。
pub const ROW_LEADING_PADDING: Pixels = px(6.0);

/// 一覧の 1 行。選択は灰色の面、フォーカスはアクセントの面で示す。
pub fn list_row(
    id: impl Into<ElementId>,
    size: ListRowSize,
    selected: bool,
    focused: bool,
    depth: usize,
    cx: &App,
) -> Stateful<Div> {
    let state = visual_state(selected, focused, false);
    let paint = paint_control(ControlVariant::Row, state, cx);
    let mut row = div()
        .id(id)
        .h(size.height())
        .w_full()
        .min_w(px(0.0))
        .flex_shrink_0()
        .pl(ROW_LEADING_PADDING + size.indent() * depth as f32)
        .pr(tokens::spacing::XS)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(paint.border)
        .bg(paint.background)
        .text_color(paint.text)
        .flex()
        .items_center()
        .gap(tokens::spacing::XS)
        .text_size(tokens::typography::FONT_SM)
        .line_height(tokens::typography::LINE_HEIGHT_SM)
        .whitespace_nowrap();
    if state == ControlState::Idle
        && let Some(hover_background) = paint.hover_background
    {
        let hover_text = paint.hover_text;
        row = row.hover(move |style| {
            let style = style.bg(hover_background);
            if let Some(text) = hover_text {
                style.text_color(text)
            } else {
                style
            }
        });
    }
    row
}
