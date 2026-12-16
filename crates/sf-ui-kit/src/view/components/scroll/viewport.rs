use super::*;
use crate::view::components::scroll::bar::scrollbar_track;

pub fn scroll_viewport(
    id: impl Into<ElementId>,
    axis: ScrollAxis,
    state: &ScrollState,
    content: impl IntoElement,
    cx: &gpui::App,
) -> gpui::Div {
    let id = id.into();
    let handle = state.handle();
    let wheel_state = state.clone();
    let mut viewport = div()
        .id(id)
        .size_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .items_start()
        .scrollbar_width(px(0.0))
        .track_scroll(&handle)
        .on_scroll_wheel(move |_, _, _| {
            wheel_state.reveal();
        })
        .child(content);

    viewport = match axis {
        ScrollAxis::Vertical => viewport.overflow_y_scroll(),
        ScrollAxis::Horizontal => viewport.overflow_x_scroll(),
        ScrollAxis::Both => viewport.overflow_scroll(),
    };

    scroll_surface(axis, state, viewport, cx)
}

/// 可変高さの各項目を直接追跡し、ナビゲーションから位置を指定できる縦スクロール。
///
/// 項目の間隔は呼び出し側が決める。背景を連続させたい画面は 0 を渡す。
pub fn scroll_items_viewport(
    id: impl Into<ElementId>,
    state: &ScrollState,
    items: Vec<gpui::Div>,
    gap: gpui::Pixels,
    on_scroll: impl Fn(&gpui::ScrollWheelEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    cx: &gpui::App,
) -> gpui::Div {
    let wheel_state = state.clone();
    let viewport = div()
        .id(id)
        .size_full()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .scrollbar_width(px(0.0))
        .overflow_y_scroll()
        .track_scroll(&state.handle())
        .flex()
        .flex_col()
        .gap(gap)
        .children(items)
        .on_scroll_wheel(move |event, window, cx| {
            wheel_state.reveal();
            on_scroll(event, window, cx);
        });
    scroll_surface(ScrollAxis::Vertical, state, viewport, cx)
}

/// 独自のスクロール要素（uniform_list等）にも既存のスクロールバーを重ねる。
pub fn scroll_surface(
    axis: ScrollAxis,
    state: &ScrollState,
    viewport: impl IntoElement,
    cx: &gpui::App,
) -> gpui::Div {
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .overflow_hidden()
        .child(viewport)
        .when(
            matches!(axis, ScrollAxis::Vertical | ScrollAxis::Both),
            |root| root.child(scrollbar_track(state.clone(), ScrollAxis::Vertical, cx)),
        )
        .when(
            matches!(axis, ScrollAxis::Horizontal | ScrollAxis::Both),
            |root| root.child(scrollbar_track(state.clone(), ScrollAxis::Horizontal, cx)),
        )
}
