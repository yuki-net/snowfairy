use super::*;
use gpui::{AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, px};
use protocol_types::extension_ui::ThemeId;

struct Fixture {
    text: Entity<SelectableText>,
    width: Pixels,
    font_size: Pixels,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "selectable-text".to_owned())
            .w(self.width)
            .text_size(self.font_size)
            .child(self.text.clone())
    }
}

fn draw(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    text: &'static str,
    width: Pixels,
) -> (
    Entity<SelectableText>,
    Entity<Fixture>,
    &'a mut VisualTestContext,
) {
    let text = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        cx.new(|cx| SelectableText::new(text, None, cx))
    });
    let (fixture, visual) = cx.add_window_view(|_, _| Fixture {
        text: text.clone(),
        width,
        font_size: px(14.),
    });
    draw(visual);
    (text, fixture, visual)
}

fn clipboard(visual: &mut VisualTestContext) -> Option<String> {
    visual.read(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// 折り返しを含む可視行の数。
fn visual_lines(text: &Entity<SelectableText>, visual: &VisualTestContext) -> usize {
    visual.read(|cx| {
        text.read(cx)
            .shaped
            .borrow()
            .as_ref()
            .expect("測定済み")
            .lines
            .iter()
            .map(|line| line.wrap_boundaries().len() + 1)
            .sum()
    })
}

/// バイト位置 `index` の文字を含む可視行の中央を指す座標。
fn point_at(
    text: &Entity<SelectableText>,
    visual: &VisualTestContext,
    index: usize,
) -> Point<Pixels> {
    visual.read(|cx| {
        let text = text.read(cx);
        let shaped = text.shaped.borrow();
        let shaped = shaped.as_ref().expect("測定済み");
        let bounds = shaped.bounds.expect("描画済み");
        let mut origin = bounds.origin;
        let mut line_start = 0;
        for line in &shaped.lines {
            let line_end = line_start + line.len();
            if index <= line_end {
                return point(
                    origin.x + line.unwrapped_layout.x_for_index(index - line_start),
                    origin.y + shaped.line_height * 0.5,
                );
            }
            origin.y += line.size(shaped.line_height).height;
            line_start = line_end + 1;
        }
        bounds.center()
    })
}

#[gpui::test]
fn drag_selects_text_and_copies_it(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "abcdefghij", px(200.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();
    let y = bounds.center().y;

    visual.simulate_mouse_down(
        point(bounds.left(), y),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 0..0);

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
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 0..10);

    visual.simulate_keystrokes("ctrl-c");
    assert_eq!(clipboard(visual).as_deref(), Some("abcdefghij"));
}

#[gpui::test]
fn drag_across_paragraphs_copies_both_lines(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "abc\ndef", px(200.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();

    visual.simulate_mouse_down(
        point(bounds.left(), bounds.top() + px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(
        point(bounds.right(), bounds.bottom() - px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(bounds.right(), bounds.bottom() - px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(visual.read(|cx| text.read(cx).selection()), 0..7);

    visual.simulate_keystrokes("ctrl-c");
    assert_eq!(clipboard(visual).as_deref(), Some("abc\ndef"));
}

#[gpui::test]
fn shift_click_extends_the_selection_from_the_previous_click(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "abcdefghij", px(200.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();
    let y = bounds.center().y;

    visual.simulate_mouse_down(
        point(bounds.left() + px(10.), y),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(bounds.left() + px(10.), y),
        MouseButton::Left,
        Modifiers::none(),
    );
    let anchor = visual.read(|cx| text.read(cx).selection()).end;
    assert!(anchor > 0 && anchor < 10);

    visual.simulate_mouse_down(
        point(bounds.right(), y),
        MouseButton::Left,
        Modifiers::shift(),
    );
    assert_eq!(visual.read(|cx| text.read(cx).selection()), anchor..10);
}

#[gpui::test]
fn selection_highlight_follows_wrapped_visual_lines(cx: &mut TestAppContext) {
    let (text, _fixture, visual) = open(cx, "abcdefghijklmnopqrstuvwxyz0123456789", px(60.));
    let bounds = visual.debug_bounds("selectable-text").unwrap();

    visual.simulate_mouse_down(
        point(bounds.left(), bounds.top() + px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(
        point(bounds.right(), bounds.bottom() - px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(bounds.right(), bounds.bottom() - px(1.)),
        MouseButton::Left,
        Modifiers::none(),
    );

    let (selection, quads, line_height) = visual.read(|cx| {
        let text = text.read(cx);
        let shaped = text.shaped.borrow();
        let shaped = shaped.as_ref().expect("測定済み");
        (
            text.selection(),
            shaped.selection_bounds(&text.selection()),
            shaped.line_height,
        )
    });
    assert_eq!(selection.end, 36);
    assert!(quads.len() > 1, "折り返した可視行ごとに矩形を作る");
    for quad in &quads {
        assert_eq!(quad.size.height, line_height);
        assert!(quad.top() >= bounds.top() && quad.bottom() <= bounds.bottom());
    }
    assert!(quads.last().unwrap().top() > quads.first().unwrap().top());
}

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
