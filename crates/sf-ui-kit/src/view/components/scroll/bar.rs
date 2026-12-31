use super::*;

pub(super) fn scrollbar_track(
    state: ScrollState,
    axis: ScrollAxis,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    let handle = state.handle();
    let max_offset = crate::view::gpui_compat::max_offset(&handle);

    let has_overflow = match axis {
        ScrollAxis::Vertical => max_offset.height > px(0.0),
        ScrollAxis::Horizontal => max_offset.width > px(0.0),
        ScrollAxis::Both => false,
    };
    let visible = state.is_visible() && has_overflow;
    let animation_state = state.clone();
    let mut track = div()
        .id(match axis {
            ScrollAxis::Vertical => "vertical-scrollbar-track",
            ScrollAxis::Horizontal => "horizontal-scrollbar-track",
            ScrollAxis::Both => "invalid-scrollbar-track",
        })
        .absolute()
        .opacity(if visible { 1.0 } else { 0.0 })
        .bg(theme::colors(cx).border_default)
        .rounded(tokens::radius::FULL)
        .cursor(CursorStyle::Arrow)
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .hover(move |style| match axis {
            ScrollAxis::Vertical => {
                if has_overflow {
                    style.opacity(1.0).w(tokens::size::PANEL_SCROLLBAR)
                } else {
                    style.opacity(0.0)
                }
            }
            ScrollAxis::Horizontal => {
                if has_overflow {
                    style.opacity(1.0).h(tokens::size::PANEL_SCROLLBAR)
                } else {
                    style.opacity(0.0)
                }
            }
            ScrollAxis::Both => style,
        })
        .child(
            canvas(
                move |_, window, _| {
                    if animation_state.is_visible() {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .size_full(),
        );

    track = match axis {
        ScrollAxis::Vertical => track.right_0().top_0().w(tokens::size::SCROLLBAR).h_full(),
        ScrollAxis::Horizontal => track
            .left_0()
            .bottom_0()
            .w_full()
            .h(tokens::size::SCROLLBAR),
        ScrollAxis::Both => return track,
    };

    track.child(scrollbar_thumb(state, axis, cx))
}

fn scrollbar_thumb(
    state: ScrollState,
    axis: ScrollAxis,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    let handle = state.handle();
    let bounds = handle.bounds();
    let viewport = bounds.size;
    let max_offset = crate::view::gpui_compat::max_offset(&handle);
    let offset = handle.offset();
    let (track_length, max_scroll, current_scroll) = match axis {
        ScrollAxis::Vertical => (viewport.height, max_offset.height, -offset.y),
        ScrollAxis::Horizontal => (viewport.width, max_offset.width, -offset.x),
        ScrollAxis::Both => return div().id("invalid-scrollbar-thumb"),
    };
    let Some(metrics) = thumb_metrics(track_length, max_scroll, current_scroll) else {
        return div().id("empty-scrollbar-thumb");
    };
    let track_origin = bounds.origin;
    let state_for_canvas = state.clone();

    div()
        .id(match axis {
            ScrollAxis::Vertical => "vertical-scrollbar-thumb",
            ScrollAxis::Horizontal => "horizontal-scrollbar-thumb",
            ScrollAxis::Both => "invalid-scrollbar-thumb",
        })
        .absolute()
        .bg(theme::colors(cx).scrollbar_thumb)
        .rounded(tokens::radius::FULL)
        .cursor(CursorStyle::Arrow)
        .occlude()
        .when(axis == ScrollAxis::Vertical, |thumb| {
            thumb
                .top(metrics.position)
                .right(px(1.0))
                .w(THUMB_SIZE)
                .h(metrics.length)
                .hover(|style| {
                    style
                        .right_0()
                        .w(tokens::size::SCROLLBAR)
                        .bg(theme::colors(cx).scrollbar_thumb_hover)
                })
        })
        .when(axis == ScrollAxis::Horizontal, |thumb| {
            thumb
                .left(metrics.position)
                .bottom(px(1.0))
                .w(metrics.length)
                .h(THUMB_SIZE)
                .hover(|style| {
                    style
                        .bottom_0()
                        .h(tokens::size::SCROLLBAR)
                        .bg(theme::colors(cx).scrollbar_thumb_hover)
                })
        })
        .child(
            canvas(
                |_, _, _| (),
                move |thumb_bounds, _, window, _| {
                    let state = state_for_canvas.clone();
                    window.on_mouse_event({
                        let state = state.clone();
                        move |event: &MouseDownEvent, _, window, cx| {
                            if event.button != MouseButton::Left
                                || !thumb_bounds.contains(&event.position)
                            {
                                return;
                            }
                            window.prevent_default();
                            cx.stop_propagation();
                            let (grab_offset, origin) = match axis {
                                ScrollAxis::Vertical => {
                                    (event.position.y - thumb_bounds.origin.y, track_origin.y)
                                }
                                ScrollAxis::Horizontal => {
                                    (event.position.x - thumb_bounds.origin.x, track_origin.x)
                                }
                                ScrollAxis::Both => return,
                            };
                            state.begin_drag(axis, f32::from(grab_offset), f32::from(origin));
                        }
                    });
                    window.on_mouse_event({
                        let state = state.clone();
                        move |_: &MouseUpEvent, _, _, _| {
                            state.end_drag();
                        }
                    });
                    window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                        if state.update_drag(event) {
                            window.refresh();
                        }
                    });
                },
            )
            .size_full(),
        )
}

pub(super) fn thumb_metrics(
    track_length: Pixels,
    max_scroll: Pixels,
    current_scroll: Pixels,
) -> Option<ThumbMetrics> {
    if track_length <= px(0.0) || max_scroll <= px(0.0) {
        return None;
    }
    let content_length = track_length + max_scroll;
    let length = (track_length * (track_length / content_length))
        .max(THUMB_MIN_LENGTH)
        .min(track_length);
    let travel = (track_length - length).max(px(0.0));
    let position = (travel * (current_scroll / max_scroll)).clamp(px(0.0), travel);
    Some(ThumbMetrics {
        position,
        length,
        travel,
    })
}

pub(super) fn scroll_for_pointer(
    pointer: Pixels,
    track_origin: Pixels,
    grab_offset: Pixels,
    travel: Pixels,
    max_scroll: Pixels,
) -> Pixels {
    if travel <= px(0.0) || max_scroll <= px(0.0) {
        return px(0.0);
    }
    let position = (pointer - track_origin - grab_offset).clamp(px(0.0), travel);
    (position / travel * max_scroll).clamp(px(0.0), max_scroll)
}
