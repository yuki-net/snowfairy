use super::*;
use gpui::{AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, px};
use sf_protocol::extension_ui::ThemeId;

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

mod editing;
