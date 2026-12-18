use super::*;

pub(super) fn action_event(action: &str, item: Option<&str>) -> UiActionEvent {
    UiActionEvent {
        node: UiNodeId::new("snowfairy.core.resources.test"),
        action: UiAction::new(action),
        item: item.map(UiItemKey::new),
        value: None,
    }
}

#[gpui::test]
fn panel_actions_route_terminate_requests(cx: &mut gpui::TestAppContext) {
    let entity = cx.update(|cx| cx.new(|_| test_feature(|_| {})));
    entity.update(cx, |feature, cx| {
        feature.on_panel_action(action_event(TERMINATE_REQUEST, Some("process-10")), cx);
        assert_eq!(
            feature.state.pending_terminate,
            Some(ProcessRootId::try_new("process-10").unwrap())
        );

        feature.on_panel_action(action_event(TERMINATE_CANCEL, Some("process-10")), cx);
        assert!(feature.state.pending_terminate.is_none());

        feature.on_panel_action(action_event(TERMINATE_REQUEST, None), cx);
        assert!(feature.state.pending_terminate.is_none());

        feature.on_panel_action(action_event(TERMINATE_REQUEST, Some("not a root id")), cx);
        assert!(feature.state.pending_terminate.is_none());
    });
}

#[gpui::test]
fn over_limit_snapshot_renders_without_dropping_the_desktop_root(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let (_, visual) = cx.add_window_view(|_, _| {
        test_feature(|feature| feature.state.snapshot = over_limit_snapshot())
    });
    draw(visual);
    assert!(
        visual
            .debug_bounds("snowfairy.core.resources.truncated")
            .is_some(),
        "the omitted-count node must be rendered"
    );
    assert!(
        visual
            .debug_bounds("process-20/snowfairy.core.resources.root-card")
            .is_some(),
        "the Desktop root must survive clamping"
    );
}

pub(super) struct TestHost;

impl ProcessConnection for TestHost {
    fn snapshot(&self, _: &WorkspaceId) -> Result<ProcessSnapshot, ProcessError> {
        Ok(ProcessSnapshot {
            sampled_at_ms: 0,
            roots: Vec::new(),
        })
    }

    fn terminate(&self, _: &WorkspaceId, _: &ProcessRootId) -> Result<(), ProcessError> {
        Ok(())
    }
}

pub(super) fn draw(visual: &mut gpui::VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

pub(super) fn test_feature(
    configure: impl FnOnce(&mut ResourceManagerFeature),
) -> ResourceManagerFeature {
    let session = ProcessSession::new(Arc::new(TestHost), None);
    let mut feature =
        ResourceManagerFeature::new(ClientWorker::new(ProcessWorker::new(session, None)), None);
    configure(&mut feature);
    feature
}

#[gpui::test]
fn mounted_panel_covers_empty_pending_and_row_gaps(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });

    let (_, empty) = cx.add_window_view(|_, _| test_feature(|_| {}));
    draw(empty);
    assert!(
        empty
            .debug_bounds("snowfairy.core.resources.empty")
            .is_some(),
        "empty state must be visible when there are no roots"
    );

    let (feature, visual) =
        cx.add_window_view(|_, _| test_feature(|feature| feature.state.snapshot = snapshot()));
    draw(visual);
    assert!(
        visual
            .debug_bounds("snowfairy.core.resources.empty")
            .is_none()
    );
    let card = visual
        .debug_bounds("process-10/snowfairy.core.resources.root-card")
        .expect("root card must be drawn");
    let origin = visual
        .debug_bounds("process-10/snowfairy.core.resources.root-origin")
        .expect("origin heading must be drawn");
    let child = visual
        .debug_bounds("11/0/snowfairy.core.resources.child-text")
        .expect("child row must be drawn");
    assert!(
        card.origin.y - (origin.origin.y + origin.size.height) >= gpui::px(3.0),
        "origin heading and root card must keep spacing"
    );
    assert!(
        child.origin.y - (card.origin.y + card.size.height) >= gpui::px(3.0),
        "root card and child rows must keep spacing"
    );
    assert!(
        visual
            .debug_bounds("process-10/snowfairy.core.resources.root-pending")
            .is_none(),
        "pending actions must stay hidden until termination is requested"
    );

    feature.update(visual, |feature, cx| {
        feature
            .state
            .begin_termination(ProcessRootId::try_new("process-10").unwrap());
        cx.notify();
    });
    draw(visual);
    assert!(
        visual
            .debug_bounds("process-10/snowfairy.core.resources.root-pending")
            .is_some(),
        "pending confirmation UI must appear after a terminate request"
    );
}
