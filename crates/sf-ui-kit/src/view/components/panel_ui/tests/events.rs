//! 描画した要素を操作・計測するテスト。

use super::*;

#[gpui::test]
fn a_hunk_button_sends_the_item_with_the_hunk_index(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        crate::view::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let ui = PanelUi::new(UiNode::new(
        "snowfairy.core.diff",
        UiNodeKind::Diff(sf_protocol::extension_ui::UiDiff {
            patch: UiBinding::text("@@ -1 +1 @@\n-one\n+two\n@@ -5 +5 @@\n-five\n+six\n"),
            action: Some(UiAction::new("snowfairy.core.stage")),
            action_label: Some("Stage".into()),
            item: Some("file-a".into()),
        }),
    ));
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let recorded = events.clone();
    let (_, visual) = cx.add_window_view(|_, _| Recording {
        ui,
        events: recorded,
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let button = visual
        .debug_bounds("snowfairy.core.diff/hunk-1")
        .expect("the second hunk has its own button");
    visual.simulate_click(button.center(), gpui::Modifiers::default());

    let events = events.borrow();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].action.as_str(), "snowfairy.core.stage");
    assert_eq!(
        events[0].item.as_ref().map(|item| item.as_str()),
        Some("file-a#1")
    );
}

#[gpui::test]
fn a_row_wraps_instead_of_overflowing_a_narrow_panel(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        crate::view::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
    });
    let button = |id: &str| {
        serde_json::json!({
            "id": id, "kind": "button",
            "label": UiBinding::literal(UiValue::Text("A fairly long button label".into())),
            "action": "snowfairy.core.stage",
        })
    };
    let buttons: Vec<_> = (0..20).map(|index| button(&format!("b{index}"))).collect();
    let ui: PanelUi = serde_json::from_value(serde_json::json!({
        "schema": 1,
        "root": { "id": "snowfairy.core.row", "kind": "row", "gap": 4.0, "children": buttons },
    }))
    .expect("valid panel");
    let (_, visual) = cx.add_window_view(|_, _| Recording {
        ui,
        events: Default::default(),
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let first = visual.debug_bounds("b0").expect("first button");
    let last = visual.debug_bounds("b19").expect("last button");
    let width = visual.update(|window, _| window.viewport_size().width);
    assert!(last.origin.y > first.origin.y, "the row wraps");
    assert!(last.right() <= width, "no button leaves the panel");
}

#[gpui::test]
fn a_button_sends_the_target_it_declares(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        crate::view::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
    });
    let ui: PanelUi = serde_json::from_value(serde_json::json!({
        "schema": 1,
        "root": {
            "id": "snowfairy.core.stage-button",
            "kind": "button",
            "label": UiBinding::literal(UiValue::Text("Stage".into())),
            "action": "snowfairy.core.stage",
            "item": "{\"p\":\"README.md\"}",
        },
    }))
    .expect("valid panel");
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let recorded = events.clone();
    let (_, visual) = cx.add_window_view(|_, _| Recording {
        ui,
        events: recorded,
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let button = visual
        .debug_bounds("snowfairy.core.stage-button")
        .expect("button");
    visual.simulate_click(button.center(), gpui::Modifiers::default());

    let events = events.borrow();
    assert_eq!(
        events[0].item.as_ref().map(|item| item.as_str()),
        Some("{\"p\":\"README.md\"}")
    );
}

struct Recording {
    ui: PanelUi,
    events: std::rc::Rc<std::cell::RefCell<Vec<sf_protocol::extension_ui::UiActionEvent>>>,
}

impl gpui::Render for Recording {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        let events = self.events.clone();
        panel_ui(
            &self.ui,
            &UiState::new(),
            move |event, _, _| events.borrow_mut().push(event),
            cx,
        )
    }
}
