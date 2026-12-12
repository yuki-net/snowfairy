use super::*;

#[gpui::test]
fn set_text_discards_selection_so_stale_offsets_are_not_copied(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "あいうえお", px(200.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();
    let y = bounds.center().y;

    visual.simulate_mouse_down(
        point(bounds.left(), y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(
        point(bounds.right(), y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(bounds.right(), y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_keystrokes("ctrl-c");
    assert_eq!(clipboard(visual).as_deref(), Some("あいうえお"));

    text.update(visual, |text, cx| text.set_text("xy", None, cx));
    draw(visual);
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 0..0);
}

#[gpui::test]
fn double_click_selects_a_word_and_triple_click_selects_a_paragraph(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "alpha beta\ngamma", px(200.));

    visual.simulate_event(MouseDownEvent {
        position: point_at(&text, visual, 7),
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 6..10);
    visual.simulate_keystrokes("ctrl-c");
    assert_eq!(clipboard(visual).as_deref(), Some("beta"));

    visual.simulate_event(MouseDownEvent {
        position: point_at(&text, visual, 13),
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 3,
        first_mouse: false,
    });
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 11..16);
}

#[gpui::test]
fn right_click_reports_the_position_for_the_caller_menu(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "abcdefghij", px(200.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();
    let reported = Rc::new(RefCell::new(None));
    let sink = reported.clone();
    let _subscription = visual.update(|_, cx| {
        cx.subscribe(&text, move |_, event: &SelectableTextEvent, _| {
            let SelectableTextEvent::ContextMenuRequested { position } = event;
            *sink.borrow_mut() = Some(*position);
        })
    });

    let position = point(bounds.left() + px(10.), bounds.center().y);
    visual.simulate_mouse_down(position, MouseButton::Right, Modifiers::none());
    assert_eq!(*reported.borrow(), Some(position));
}
#[gpui::test]
fn drag_continues_outside_the_element_and_ends_on_release_outside(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "abcdefghij", px(200.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();
    let outside = point(bounds.right() + px(40.), bounds.bottom() + px(40.));

    visual.simulate_mouse_down(
        point(bounds.left(), bounds.center().y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 0..10);

    visual.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(
        point(bounds.left(), bounds.center().y),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(
        visual.read(|cx| text.read(cx).selection()),
        0..10,
        "要素の外で離した後はドラッグを続けない"
    );
}

#[gpui::test]
fn click_on_a_paragraph_boundary_maps_to_the_nearest_text(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(
        cx,
        "abc
def",
        px(200.),
    );
    let bounds = visual.debug_bounds("selectable-text").unwrap();
    let line_height = visual.read(|cx| {
        text.read(cx)
            .shaped
            .borrow()
            .as_ref()
            .expect("測定済み")
            .line_height
    });

    // 1 段落目の下端ちょうどは次段落の先頭として扱う
    visual.simulate_mouse_down(
        point(bounds.left(), bounds.top() + line_height),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 4..4);

    // 最終段落の下端ちょうどは x で位置を決める
    visual.simulate_mouse_down(
        point(bounds.left(), bounds.bottom()),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 4..4);
}

#[gpui::test]
fn font_size_change_shapes_the_text_again(cx: &mut TestAppContext) {
    let (text, fixture, visual) = open(cx, "abcdefghijklmnopqrstuvwxyz0123456789", px(60.));
    let height_before = visual.debug_bounds("selectable-text").unwrap().size.height;
    let lines_before = visual_lines(&text, visual);

    fixture.update(visual, |fixture, cx| {
        fixture.font_size = px(28.);
        cx.notify();
    });
    draw(visual);

    let lines_after = visual_lines(&text, visual);
    assert!(
        lines_after > lines_before,
        "文字を大きくすると折り返しが増える（{lines_before} → {lines_after}）"
    );
    assert!(visual.debug_bounds("selectable-text").unwrap().size.height > height_before);
}
