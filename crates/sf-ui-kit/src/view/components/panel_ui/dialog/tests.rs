use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext, Entity, Focusable, Modifiers, Render, Subscription, TestAppContext,
    VisualTestContext, div, prelude::*,
};
use sf_protocol::extension_ui::DialogField;

use super::*;

struct Observer {
    _subscription: Subscription,
}

impl Render for Observer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct Fixture {
    dialog: Entity<PanelDialog>,
    results: Rc<RefCell<Vec<DialogResult>>>,
    _observer: Entity<Observer>,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.dialog.clone())
    }
}

fn open_dialog(
    cx: &mut TestAppContext,
    request: DialogRequest,
) -> (Entity<Fixture>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::view::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    cx.add_window_view(|_, cx| {
        let dialog = cx.new(|cx| PanelDialog::new(request, cx));
        let results = Rc::new(RefCell::new(Vec::new()));
        let collected = results.clone();
        let observed = dialog.clone();
        let observer = cx.new(|cx| {
            let subscription = cx.subscribe(
                &observed,
                move |_: &mut Observer, _, result: &DialogResult, _| {
                    collected.borrow_mut().push(result.clone());
                },
            );
            Observer {
                _subscription: subscription,
            }
        });
        Fixture {
            dialog,
            results,
            _observer: observer,
        }
    })
}

fn draw(visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

#[gpui::test]
fn confirm_button_returns_input_values_with_the_request_id(cx: &mut TestAppContext) {
    let request = DialogRequest::new("dev.example.rename", "Rename", "OK")
        .cancel("Cancel")
        .field(DialogField::new("name", "Name"));
    let (fixture, visual) = open_dialog(cx, request);
    fixture.update(&mut *visual, |fixture, cx| {
        fixture.dialog.update(cx, |dialog, cx| {
            dialog.set_field_value("name", "new name", cx)
        });
    });
    draw(&mut *visual);
    let button = visual
        .debug_bounds("snowfairy.core.dialog.dev.example.rename.confirm")
        .expect("confirm button must be drawn");
    visual.simulate_click(button.center(), Modifiers::none());
    visual.run_until_parked();
    let results = fixture.read_with(&*visual, |fixture, _| fixture.results.borrow().clone());
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].request_id, "dev.example.rename");
    let DialogOutcome::Confirmed(values) = &results[0].outcome else {
        panic!("confirm must produce a confirmed result");
    };
    assert_eq!(values.get("name"), Some("new name"));
}

#[gpui::test]
fn typed_text_reaches_the_focused_field_through_dispatch_keystroke(cx: &mut TestAppContext) {
    let request = DialogRequest::new("dev.example.typing", "Rename", "OK")
        .cancel("Cancel")
        .field(DialogField::new("name", "Name"));
    let (fixture, visual) = open_dialog(cx, request);
    draw(&mut *visual);
    visual.simulate_input("ab");
    visual.run_until_parked();
    let button = visual
        .debug_bounds("snowfairy.core.dialog.dev.example.typing.confirm")
        .expect("confirm button must be drawn");
    visual.simulate_click(button.center(), Modifiers::none());
    visual.run_until_parked();
    let results = fixture.read_with(&*visual, |fixture, _| fixture.results.borrow().clone());
    assert_eq!(results.len(), 1);
    let DialogOutcome::Confirmed(values) = &results[0].outcome else {
        panic!("confirm must produce a confirmed result");
    };
    assert_eq!(values.get("name"), Some("ab"));
}

#[gpui::test]
fn backdrop_click_cancels_the_dialog(cx: &mut TestAppContext) {
    let request = DialogRequest::new("dev.example.backdrop", "Delete?", "Delete").cancel("Cancel");
    let (fixture, visual) = open_dialog(cx, request);
    draw(&mut *visual);
    let overlay = visual
        .debug_bounds("snowfairy.core.dialog.dev.example.backdrop.overlay")
        .expect("overlay must be drawn");
    visual.simulate_click(
        overlay.origin + gpui::point(px(4.0), px(4.0)),
        Modifiers::none(),
    );
    visual.run_until_parked();
    let results = fixture.read_with(&*visual, |fixture, _| fixture.results.borrow().clone());
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].outcome, DialogOutcome::Cancelled);
}

#[gpui::test]
fn cancel_button_returns_a_cancelled_result(cx: &mut TestAppContext) {
    let request = DialogRequest::new("dev.example.delete", "Delete?", "Delete").cancel("Cancel");
    let (fixture, visual) = open_dialog(cx, request);
    draw(&mut *visual);
    let button = visual
        .debug_bounds("snowfairy.core.dialog.dev.example.delete.cancel")
        .expect("cancel button must be drawn");
    visual.simulate_click(button.center(), Modifiers::none());
    visual.run_until_parked();
    let results = fixture.read_with(&*visual, |fixture, _| fixture.results.borrow().clone());
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].outcome, DialogOutcome::Cancelled);
}

#[gpui::test]
fn escape_cancels_and_enter_confirms(cx: &mut TestAppContext) {
    let request = DialogRequest::new("dev.example.escape", "Continue?", "OK").cancel("Cancel");
    let (fixture, visual) = open_dialog(cx, request);
    draw(&mut *visual);
    visual.update(|window, cx| {
        let focus = fixture.read(cx).dialog.read(cx).focus_handle(cx);
        window.focus(&focus);
    });
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(
        fixture.read_with(&*visual, |fixture, _| fixture.results.borrow().clone()),
        vec![DialogResult {
            request_id: "dev.example.escape".into(),
            outcome: DialogOutcome::Cancelled,
        }]
    );

    let request = DialogRequest::new("dev.example.enter", "Continue?", "OK").cancel("Cancel");
    let (fixture, visual) = open_dialog(cx, request);
    draw(&mut *visual);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let results = fixture.read_with(&*visual, |fixture, _| fixture.results.borrow().clone());
    assert_eq!(results.len(), 1);
    assert!(matches!(results[0].outcome, DialogOutcome::Confirmed(_)));
}

#[gpui::test]
fn dialog_renders_through_the_shared_panel_renderer(cx: &mut TestAppContext) {
    let request = DialogRequest::new("dev.example.render", "Render", "OK")
        .message("Body")
        .cancel("Cancel")
        .field(DialogField::new("name", "Name"));
    let (_fixture, visual) = open_dialog(cx, request);
    draw(&mut *visual);
    assert!(
        visual
            .debug_bounds("snowfairy.core.dialog.dev.example.render.title")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("snowfairy.core.dialog.dev.example.render.field.name")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("snowfairy.core.dialog.dev.example.render")
            .is_some()
    );
}
