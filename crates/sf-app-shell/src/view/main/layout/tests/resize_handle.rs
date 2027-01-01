use super::*;
use gpui::{Modifiers, MouseButton, Render, point, size};
use sf_ui_kit::components::RESIZE_HANDLE_HITBOX;

struct Empty;
impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn init_theme(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
}

pub(super) fn shell_fixture<'a>(
    cx: &'a mut gpui::TestAppContext,
    label: &str,
    open_left: bool,
) -> (gpui::Entity<Shell>, &'a mut gpui::VisualTestContext) {
    init_theme(cx);
    cx.add_window_view(|_, cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        if open_left {
            shell
                .shell
                .layout
                .open_tab(ZonePosition::Left, PanelTab::tool(label))
                .unwrap();
        } else {
            shell.shell.layout.set_zone_open(ZonePosition::Left, false);
            let now = sf_ui_kit::time::Instant::now();
            shell
                .shell
                .layout
                .finish_due_closes(now + crate::model::panel_transition::PANEL_ANIMATION_DURATION);
        }
        shell
    })
}

#[gpui::test]
fn zone_resize_handle_tracks_drag_and_releases(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = shell_fixture(cx, "a", true);
    visual.simulate_resize(size(px(1200.0), px(800.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let bounds = visual.debug_bounds("shell-resize-handle-left").unwrap();
    assert_eq!(bounds.size.width, px(RESIZE_HANDLE_HITBOX));
    let before = shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone(ZonePosition::Left).extent_ratio
    });

    visual.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert_eq!(shell.shell.resizing, Some(ResizeTarget::Left));
    });

    let drag = point(bounds.center().x + px(40.0), bounds.center().y);
    visual.simulate_mouse_move(drag, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let after = shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone(ZonePosition::Left).extent_ratio
    });
    assert_ne!(after, before);

    visual.simulate_mouse_up(drag, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert_eq!(shell.shell.resizing, None);
        assert!(shell.shell.resize_start_pos.is_none());
    });
}

#[gpui::test]
fn closed_zone_handle_drag_reveals_the_zone(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = shell_fixture(cx, "a", false);
    visual.simulate_resize(size(px(1200.0), px(800.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(!shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone_open(ZonePosition::Left)
    }));
    let bounds = visual.debug_bounds("shell-resize-handle-left").unwrap();
    assert_eq!(bounds.size.width, px(RESIZE_HANDLE_HITBOX));

    let start = bounds.center();
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    visual.simulate_mouse_move(
        point(px(160.0), start.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert!(shell.shell.layout.zone_open(ZonePosition::Left));
        assert!(shell.shell.layout.zone(ZonePosition::Left).extent_ratio > 0.0);
    });

    visual.simulate_mouse_up(
        point(px(160.0), start.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert_eq!(shell.shell.resizing, None);
    });
}

#[gpui::test]
fn panel_boundary_handle_drags_a_split_boundary(cx: &mut gpui::TestAppContext) {
    init_theme(cx);
    let (shell, visual) = cx.add_window_view(|_, cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        let b = PanelTab::tool("b");
        shell
            .shell
            .layout
            .open_tab(ZonePosition::Left, b.clone())
            .unwrap();
        let source = shell.shell.layout.find_tab(&b).unwrap();
        let drop = PanelDrop::Edge {
            panel: source.clone(),
            edge: PanelEdge::Right,
        };
        shell
            .shell
            .layout
            .drop_tab(
                &source,
                &b,
                &drop,
                (1200.0, 800.0),
                sf_ui_kit::time::Instant::now(),
            )
            .unwrap();
        shell
    });
    visual.simulate_resize(size(px(1200.0), px(800.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let (selector, axis, before) = shell.read_with(visual, |shell, _| {
        let geometry = shell.dock_geometry.borrow().clone().unwrap();
        let boundary = geometry.panel_boundaries.first().cloned().unwrap();
        let selector = crate::view::main::resize_handles::panel_selector(&boundary);
        let before: Vec<(f32, f32)> = geometry
            .panels
            .values()
            .map(|rect| (rect.width, rect.height))
            .collect();
        (selector, boundary.axis, before)
    });
    let selector: &'static str = Box::leak(selector.into_boxed_str());
    let bounds = visual.debug_bounds(selector).unwrap();
    match axis {
        crate::model::panel_layout::Axis::Horizontal => {
            assert_eq!(bounds.size.width, px(RESIZE_HANDLE_HITBOX));
            assert!(bounds.size.height > px(RESIZE_HANDLE_HITBOX));
        }
        crate::model::panel_layout::Axis::Vertical => {
            assert_eq!(bounds.size.height, px(RESIZE_HANDLE_HITBOX));
            assert!(bounds.size.width > px(RESIZE_HANDLE_HITBOX));
        }
    }

    let start = bounds.center();
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(shell.read_with(visual, |shell, _| shell.shell.panel_resize.is_some()));
    let end = match axis {
        crate::model::panel_layout::Axis::Horizontal => point(start.x + px(30.0), start.y),
        crate::model::panel_layout::Axis::Vertical => point(start.x, start.y + px(30.0)),
    };
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let after = shell.read_with(visual, |shell, _| {
        let geometry = shell.dock_geometry.borrow().clone().unwrap();
        geometry
            .panels
            .values()
            .map(|rect| (rect.width, rect.height))
            .collect::<Vec<_>>()
    });
    assert_ne!(before, after);
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(shell.read_with(visual, |shell, _| shell.shell.panel_resize.is_none()));
}

#[gpui::test]
fn bottom_reveal_handle_sits_below_the_frame_in_the_footer_strip(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = shell_fixture(cx, "a", true);
    visual.simulate_resize(size(px(1200.0), px(800.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let (frame_bottom, main_left, main_width, bottom_band) = shell.read_with(visual, |shell, _| {
        let geometry = shell.dock_geometry.borrow().clone().unwrap();
        let main = geometry.zones.get(&ZonePosition::Main).unwrap();
        (
            geometry.frame.y + geometry.frame.height,
            main.x,
            main.width,
            geometry.bottom_band,
        )
    });
    assert!(bottom_band >= 7.0);
    let bounds = visual.debug_bounds("shell-resize-handle-bottom").unwrap();
    assert!((f32::from(bounds.origin.y) - (frame_bottom + 2.0)).abs() < 0.01);
    assert!((f32::from(bounds.origin.x) - main_left).abs() < 1.0);
    assert!((f32::from(bounds.size.width) - main_width).abs() < 1.0);
    assert!((f32::from(bounds.size.width) - main_width).abs() < 1.0);
    assert_eq!(f32::from(bounds.size.height), 5.0);
}
