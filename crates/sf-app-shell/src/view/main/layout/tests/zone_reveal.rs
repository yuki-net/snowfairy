use super::resize_handle::shell_fixture;
use super::*;
use gpui::{Modifiers, MouseButton, point, size};

#[gpui::test]
fn bottom_reveal_handle_drag_opens_and_resizes_the_zone(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = shell_fixture(cx, "a", true);
    visual.simulate_resize(size(px(1200.0), px(800.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(!shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone_open(ZonePosition::Bottom)
    }));
    let before_main_height = shell.read_with(visual, |shell, _| {
        shell
            .dock_geometry
            .borrow()
            .as_ref()
            .unwrap()
            .zones
            .get(&ZonePosition::Main)
            .unwrap()
            .height
    });
    let bounds = visual.debug_bounds("shell-resize-handle-bottom").unwrap();
    let start = bounds.center();
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert_eq!(shell.shell.resizing, Some(ResizeTarget::Bottom));
    });
    let end = point(start.x, start.y - px(160.0));
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert!(shell.shell.layout.zone_open(ZonePosition::Bottom));
        assert!(shell.shell.layout.zone(ZonePosition::Bottom).extent_ratio > 0.0);
    });
    shell.update(visual, |shell, cx| {
        let now = sf_ui_kit::time::Instant::now();
        shell
            .shell
            .layout
            .finish_due_closes(now + crate::model::panel_transition::PANEL_ANIMATION_DURATION);
        cx.notify();
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let after_main_height = shell.read_with(visual, |shell, _| {
        shell
            .dock_geometry
            .borrow()
            .as_ref()
            .unwrap()
            .zones
            .get(&ZonePosition::Main)
            .unwrap()
            .height
    });
    assert!(after_main_height < before_main_height);

    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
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
fn compact_closed_zone_handle_opens_without_resizing(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = shell_fixture(cx, "a", false);
    visual.simulate_resize(size(px(900.0), px(800.0)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(!shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone_open(ZonePosition::Left)
    }));
    let ratio_before = shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone(ZonePosition::Left).extent_ratio
    });
    let bounds = visual.debug_bounds("shell-resize-handle-left").unwrap();
    let start = bounds.center();
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert!(shell.shell.layout.zone_open(ZonePosition::Left));
        assert_eq!(shell.shell.resizing, None);
    });
    let drag = point(start.x + px(80.0), start.y);
    visual.simulate_mouse_move(drag, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert_eq!(
            shell.shell.layout.zone(ZonePosition::Left).extent_ratio,
            ratio_before
        );
        assert_eq!(shell.shell.resizing, None);
    });
    visual.simulate_mouse_up(drag, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });

    shell.update(visual, |shell, cx| {
        let now = sf_ui_kit::time::Instant::now();
        shell
            .shell
            .layout
            .finish_due_closes(now + crate::model::panel_transition::PANEL_ANIMATION_DURATION);
        cx.notify();
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let bounds = visual.debug_bounds("shell-resize-handle-left").unwrap();
    let start = bounds.center();
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let drag = point(start.x + px(80.0), start.y);
    visual.simulate_mouse_move(drag, MouseButton::Left, Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    shell.read_with(visual, |shell, _| {
        assert_eq!(
            shell.shell.layout.zone(ZonePosition::Left).extent_ratio,
            ratio_before
        );
        assert_eq!(shell.shell.resizing, None);
    });
    visual.simulate_mouse_up(drag, MouseButton::Left, Modifiers::none());
}
