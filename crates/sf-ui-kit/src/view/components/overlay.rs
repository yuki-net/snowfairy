//! 画面全体に重ねる部品（背景を暗くする幕・確認ダイアログの面・右下の通知）。

use gpui::{App, Div, ElementId, Stateful, div, prelude::*, px, relative};

use super::{SurfaceVariant, surface};
use crate::{view::theme, view::tokens};

/// 確認ダイアログの幅。
const DIALOG_WIDTH: f32 = 440.0;
/// 右下の通知の最大幅。
const TOAST_MAX_WIDTH: f32 = 360.0;

/// 画面全体を覆い、中央に子を置く暗い幕。
pub fn modal_backdrop() -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x00000066))
}

/// 幕の中央に置く確認ダイアログの面。
pub fn dialog_card(cx: &App) -> Div {
    surface(SurfaceVariant::Popover, cx)
        .w(px(DIALOG_WIDTH))
        .max_w(relative(0.9))
        .p(tokens::spacing::XL)
        .flex()
        .flex_col()
        .gap(tokens::spacing::MD)
}

/// 右下に浮かべる短い通知。
pub fn toast(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .absolute()
        .bottom(tokens::spacing::LG)
        .right(tokens::spacing::LG)
        .max_w(px(TOAST_MAX_WIDTH))
        .p(tokens::spacing::MD)
        .rounded(tokens::radius::MENU)
        .border_1()
        .border_color(colors.border_floating)
        .bg(colors.surface_floating)
        .flex()
        .flex_col()
        .gap_1()
}
