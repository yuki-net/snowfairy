use super::*;

#[gpui::test]
fn unresolved_and_mistyped_bindings_use_visible_fallbacks(test_cx: &mut gpui::TestAppContext) {
    test_cx.update(|cx| {
        crate::view::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
        let state = UiState::new();
        let renderer = Renderer {
            state: &state,
            inputs: &PanelUiInputs::new(),
            handler: Rc::new(|_, _, _| {}),
            cx,
            rendered: Cell::new(0),
        };
        let missing = UiBinding::state("missing");
        assert!(!renderer.boolean(&missing, None));
        assert_eq!(renderer.text_value(&missing, None), "");
        assert!(renderer.items(&missing, None).is_empty());

        let mut mistyped = UiState::new();
        mistyped.text("flag", "yes");
        mistyped.boolean("label", true);
        let renderer = Renderer {
            state: &mistyped,
            inputs: &PanelUiInputs::new(),
            handler: Rc::new(|_, _, _| {}),
            cx,
            rendered: Cell::new(0),
        };
        assert!(!renderer.boolean(&UiBinding::state("flag"), None));
        assert_eq!(renderer.text_value(&UiBinding::state("label"), None), "");

        let item = UiItem::new("row-1");
        assert_eq!(
            renderer.element_id(
                &UiNode::new("node", UiNodeKind::Separator(UiSeparator { spacing: 0.0 })),
                Some(&item)
            ),
            SharedString::new("row-1/node")
        );
    });
}
