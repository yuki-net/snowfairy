use std::cell::Cell;

use gpui::{CursorStyle, Modifiers, MouseButton, Render, point, px, rgba, size};

use super::*;
use crate::view::theme;

#[test]
fn gradient_center_clamps_to_air_edges() {
    assert_eq!(gradient_ratio(px(-10.0), px(0.0), px(100.0)), 0.05);
    assert_eq!(gradient_ratio(px(25.0), px(0.0), px(100.0)), 0.25);
    assert_eq!(gradient_ratio(px(110.0), px(0.0), px(100.0)), 0.95);
    assert_eq!(gradient_ratio(px(0.0), px(0.0), px(0.0)), 0.5);
}

#[test]
fn pointer_gradient_follows_only_the_axis_direction() {
    let bounds = gpui::Bounds::new(point(px(100.0), px(50.0)), size(px(10.0), px(200.0)));
    assert_eq!(
        pointer_gradient_ratio(ResizeAxis::Horizontal, point(px(104.0), px(100.0)), bounds),
        0.25
    );
    assert_eq!(
        pointer_gradient_ratio(ResizeAxis::Vertical, point(px(105.0), px(190.0)), bounds),
        0.5
    );
}

#[test]
fn palette_is_built_from_accent_only() {
    let accent = rgba(0xf5a623ff);
    let palette = create_resize_palette(accent, 0.3);
    assert_eq!(palette.regular, rgba(0x00000000));
    assert_eq!(palette.edge, rgba(0x00000000));
    assert_eq!(palette.pressed, accent);
    let hovered = create_resize_palette(accent, 0.3).hovered;
    assert_eq!(
        (hovered.r, hovered.g, hovered.b),
        (accent.r, accent.g, accent.b)
    );
    assert!((hovered.a - 0.3).abs() < 1e-6);
    assert_eq!(create_resize_palette(accent, 1.0).hovered, accent);
}

#[test]
fn centered_hitbox_matches_react_model() {
    assert_eq!(
        centered_handle_rect(ResizeAxis::Horizontal, 10.0, 20.0, 8.0, 300.0),
        ResizeHandleRect {
            left: 11.5,
            top: 20.0,
            width: RESIZE_HANDLE_HITBOX,
            height: 300.0,
        }
    );
    assert_eq!(
        centered_handle_rect(ResizeAxis::Vertical, 10.0, 20.0, 300.0, 8.0),
        ResizeHandleRect {
            left: 10.0,
            top: 21.5,
            width: 300.0,
            height: RESIZE_HANDLE_HITBOX,
        }
    );
}

#[test]
fn opacity_applies_to_alpha_only() {
    let accent = rgba(0x0870e4ff);
    let faded = apply_opacity(accent, 0.5);
    assert_eq!((faded.r, faded.g, faded.b), (accent.r, accent.g, accent.b));
    assert!((faded.a - 0.5).abs() < 1e-6);
}

#[test]
fn resize_axes_use_edge_cursors() {
    assert_eq!(ResizeAxis::Horizontal.cursor(), CursorStyle::ResizeRight);
    assert_eq!(ResizeAxis::Vertical.cursor(), CursorStyle::ResizeDown);
}

struct Fixture {
    handle: ResizeHandle,
    starts: Rc<Cell<usize>>,
    options: ResizeHandleOptions,
    blocked: Rc<Cell<bool>>,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let starts = self.starts.clone();
        let on_start: ResizeStart = Rc::new(move |_, _, _| {
            starts.set(starts.get() + 1);
        });
        div()
            .relative()
            .w(px(8.0))
            .h(px(100.0))
            .flex()
            .items_center()
            .justify_center()
            .child(self.handle.render(self.options, on_start, cx))
            .when(self.blocked.get(), |root| {
                root.child(
                    div()
                        .id("test-resize-occluder")
                        .absolute()
                        .left_0()
                        .top_0()
                        .size_full()
                        .occlude(),
                )
            })
    }
}

#[gpui::test]
fn resize_handle_tracks_coordinates_hover_press_drag_and_release(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
    });
    let accent = cx.update(|cx| theme::colors(cx).accent_base);
    let starts = Rc::new(Cell::new(0));
    let handle = ResizeHandle::new(ResizeAxis::Horizontal, "test-resize-handle");
    let (_view, visual) = cx.add_window_view(|_, _| Fixture {
        handle: handle.clone(),
        starts: starts.clone(),
        options: ResizeHandleOptions::default(),
        blocked: Rc::new(Cell::new(false)),
    });
    visual.simulate_resize(size(px(200.0), px(100.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let bounds = visual.debug_bounds("test-resize-handle").unwrap();
    assert_eq!(bounds.size.width, px(RESIZE_HANDLE_HITBOX));
    assert_eq!(bounds.size.height, px(100.0));

    visual.simulate_mouse_move(point(px(3.0), px(25.0)), None, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(handle.inner.state.borrow().interaction.hovered);
    assert_eq!(
        handle.inner.last_frame.borrow().unwrap().center_ratio,
        Some(0.25)
    );

    visual.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(handle.inner.state.borrow().interaction.pressed);
    assert_eq!(starts.get(), 1);
    assert_eq!(handle.inner.state.borrow().center_color.target, accent);

    visual.simulate_mouse_move(
        point(px(3.0), px(-20.0)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(handle.inner.state.borrow().interaction.dragging);
    assert_eq!(
        handle.inner.last_frame.borrow().unwrap().center_ratio,
        Some(0.05)
    );

    visual.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let interaction = handle.inner.state.borrow().interaction;
    assert!(!interaction.pressed);
    assert!(!interaction.dragging);
    assert!(interaction.hovered);

    visual.simulate_mouse_move(point(px(50.0), px(50.0)), None, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(!handle.inner.state.borrow().interaction.hovered);
    assert_eq!(handle.inner.state.borrow().opacity.target, 0.0);
}

#[gpui::test]
fn active_session_holds_pressed_opacity_and_thickness(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
    });
    let accent = cx.update(|cx| theme::colors(cx).accent_base);
    let handle = ResizeHandle::new(ResizeAxis::Vertical, "active-resize-handle");
    let (_view, visual) = cx.add_window_view(|_, _| Fixture {
        handle: handle.clone(),
        starts: Rc::new(Cell::new(0)),
        options: ResizeHandleOptions::default().active(true),
        blocked: Rc::new(Cell::new(false)),
    });
    visual.simulate_resize(size(px(200.0), px(20.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let state = handle.inner.state.borrow();
    assert_eq!(state.opacity.target, 1.0);
    assert_eq!(state.thickness.target, HOVER_THICKNESS);
    assert_eq!(state.center_color.target, accent);
}

#[gpui::test]
fn occluded_resize_handle_neither_hovers_nor_starts(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
    });
    let starts = Rc::new(Cell::new(0));
    let blocked = Rc::new(Cell::new(false));
    let handle = ResizeHandle::new(ResizeAxis::Horizontal, "occluded-resize-handle");
    let (_view, visual) = cx.add_window_view(|_, _| Fixture {
        handle: handle.clone(),
        starts: starts.clone(),
        options: ResizeHandleOptions::default(),
        blocked: blocked.clone(),
    });
    visual.simulate_resize(size(px(200.0), px(100.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let bounds = visual.debug_bounds("occluded-resize-handle").unwrap();

    blocked.set(true);
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    visual.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(!handle.inner.state.borrow().interaction.hovered);

    visual.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert_eq!(starts.get(), 0);
    assert!(!handle.inner.state.borrow().interaction.pressed);
}
