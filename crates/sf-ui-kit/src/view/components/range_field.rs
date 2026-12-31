use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Stateful, Window, canvas, div, fill, prelude::*, px,
};

use crate::view::theme;

type RangeChangeHandler = Rc<dyn Fn(i64, &mut Window, &mut App)>;

/// 範囲つき数値スライダー。モックの input[type=range] 相当の見た目と操作を提供する。
#[allow(clippy::too_many_arguments)]
pub fn range_field(
    id: impl Into<ElementId>,
    min: i64,
    max: i64,
    step: i64,
    value: i64,
    on_change: impl Fn(i64, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<gpui::Div> {
    let colors = theme::colors(cx);
    let fraction = if max > min {
        ((value - min) as f32 / (max - min) as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let on_change: RangeChangeHandler = Rc::new(on_change);
    let dragging = Rc::new(std::cell::Cell::new(false));
    div()
        .id(id)
        .relative()
        .h(px(16.0))
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .child(
            canvas(
                move |_, _, _| (),
                move |bounds, _, window, _cx| {
                    let track_height = px(4.0);
                    let thumb_size = px(10.0);
                    let inset = thumb_size / 2.0;
                    let track_y = bounds.origin.y + (bounds.size.height - track_height) / 2.0;
                    let mut track = fill(
                        Bounds::new(
                            gpui::point(bounds.origin.x + inset, track_y),
                            gpui::size(
                                (bounds.size.width - inset * 2.0).max(px(0.0)),
                                track_height,
                            ),
                        ),
                        colors.border_default,
                    );
                    track.corner_radii = px(2.0).into();
                    window.paint_quad(track);

                    let usable = (bounds.size.width - inset * 2.0).max(px(0.0));
                    let fill_width = usable * fraction;
                    if fill_width > px(0.0) {
                        let mut fill_quad = fill(
                            Bounds::new(
                                gpui::point(bounds.origin.x + inset, track_y),
                                gpui::size(fill_width, track_height),
                            ),
                            colors.accent_base,
                        );
                        fill_quad.corner_radii = px(2.0).into();
                        window.paint_quad(fill_quad);
                    }
                    let thumb_x = bounds.origin.x + inset + usable * fraction - thumb_size / 2.0;
                    let thumb_y = bounds.origin.y + (bounds.size.height - thumb_size) / 2.0;
                    let mut thumb = fill(
                        Bounds::new(
                            gpui::point(thumb_x, thumb_y),
                            gpui::size(thumb_size, thumb_size),
                        ),
                        colors.accent_base,
                    );
                    thumb.corner_radii = px(5.0).into();
                    window.paint_quad(thumb);

                    let update = {
                        let on_change = on_change.clone();
                        move |x: Pixels, window: &mut Window, cx: &mut App| {
                            let usable = (bounds.size.width - inset * 2.0).max(px(0.0));
                            let local = x - bounds.origin.x - inset;
                            let ratio = if usable > px(0.0) {
                                (f32::from(local) / f32::from(usable)).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let raw = min as f32 + (max - min) as f32 * ratio;
                            let step = step.max(1);
                            let steps = ((raw - min as f32) / step as f32).round() as i64;
                            let next = (min + steps * step).clamp(min, max);
                            on_change(next, window, cx);
                        }
                    };
                    let update = Rc::new(update);
                    let dragging_down = dragging.clone();
                    window.on_mouse_event({
                        let update = update.clone();
                        move |event: &MouseDownEvent, _, window, cx| {
                            if event.button != MouseButton::Left
                                || !bounds.contains(&event.position)
                            {
                                return;
                            }
                            window.prevent_default();
                            cx.stop_propagation();
                            dragging_down.set(true);
                            update(event.position.x, window, cx);
                        }
                    });
                    let dragging_move = dragging.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                        if dragging_move.get() {
                            update(event.position.x, window, cx);
                        }
                    });
                    let dragging_up = dragging.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                        dragging_up.set(false);
                    });
                },
            )
            .size_full(),
        )
}
