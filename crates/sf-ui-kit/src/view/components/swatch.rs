use gpui::{App, ClickEvent, ElementId, Rgba, Stateful, Window, div, prelude::*, px};

use super::{Icon, IconName};
use crate::{view::theme, view::tokens};

/// 色を選ぶラジオ。選択はチップの周りのリングで示す。
pub fn swatch(
    id: impl Into<ElementId>,
    fill: Rgba,
    selected: bool,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<gpui::Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .size(tokens::size::SWATCH_RING)
        .flex()
        .items_center()
        .justify_center()
        .rounded(tokens::radius::SURFACE)
        .border_1()
        .border_color(if selected {
            colors.text_primary
        } else {
            gpui::rgba(0x00000000)
        })
        .hover(move |style| {
            if selected {
                style
            } else {
                style.border_color(colors.text_tertiary)
            }
        })
        .cursor_pointer()
        .child(
            div()
                .size(tokens::size::SWATCH_SIZE)
                .rounded(tokens::radius::INSET)
                .bg(fill)
                .flex()
                .items_center()
                .justify_center()
                .when(selected, |chip| {
                    chip.child(
                        Icon::new(IconName::Check)
                            .size(px(11.0))
                            .color(colors.accent_on_accent),
                    )
                }),
        )
        .on_click(on_select)
}
