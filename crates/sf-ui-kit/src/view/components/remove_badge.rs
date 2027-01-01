use gpui::{App, ClickEvent, Div, ElementId, MouseButton, Stateful, Window, div, prelude::*, px};

use super::{ControlVariant, paint_control, visual_state};
use crate::view::tokens;

/// ツールバーや通知行の右上に重ねる丸い削除バッジ。
pub fn remove_badge_button(
    id: impl Into<ElementId>,
    on_remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let paint = paint_control(
        ControlVariant::DangerOutline,
        visual_state(false, false, false),
        cx,
    );
    let hover_border = paint.hover_border;
    let hover_background = paint.hover_background;
    let hover_text = paint.hover_text;
    let text_color = paint.text;
    let border_color = paint.border;
    let background = paint.background;
    div()
        .id(id)
        .size(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(border_color)
        .bg(background)
        .text_color(text_color)
        .text_size(tokens::typography::FONT_XS)
        .line_height(tokens::typography::FONT_XS)
        .cursor(gpui::CursorStyle::PointingHand)
        .occlude()
        .hover(move |mut style| {
            if let Some(border) = hover_border {
                style = style.border_color(border);
            }
            if let Some(background) = hover_background {
                style = style.bg(background);
            }
            if let Some(text) = hover_text {
                style = style.text_color(text);
            }
            style
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_remove(event, window, cx);
        })
        .child("×")
}
