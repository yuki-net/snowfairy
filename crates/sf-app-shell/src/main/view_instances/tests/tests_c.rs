use super::*;

#[gpui::test]
fn unbound_restored_resource_requires_confirmation_until_status_is_known(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
        let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
        let document = cx.new(|_| Empty);
        let shell = cx.new(|cx| {
            let mut shell = Shell::new(
                document.into(),
                HashMap::new(),
                crate::test_support::registry(),
                cx,
            );
            let view = ViewId::new(id::VIEW_TERMINAL);
            shell.set_view_available(view.clone(), false, cx);
            shell.configure_view_lifecycles(lifecycle, view, cx);
            shell
        });
        shell.update(cx, |shell, cx| {
            let view = ViewId::new(id::VIEW_TERMINAL);
            let tab = PanelTab::external(view.clone(), "restored:one", Some("resource".into()));
            shell
                .shell
                .layout
                .open_tab(ZonePosition::Bottom, tab.clone())
                .unwrap();
            assert!(shell.tool_close_requires_confirmation(&tab, cx));
            assert!(shell.running_work_requires_confirmation(cx));
            shell.set_view_available(view, true, cx);
            assert!(!shell.tool_close_requires_confirmation(&tab, cx));
        });
    });
}

#[gpui::test]
fn window_close_detects_running_work_even_when_tab_is_pinned(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
        let lifecycle = Rc::new(RefCell::new(RecordingLifecycle {
            requires_confirmation: true,
            ..Default::default()
        }));
        let document = cx.new(|_| Empty);
        let shell = cx.new(|cx| {
            let mut shell = Shell::new(
                document.into(),
                HashMap::new(),
                crate::test_support::registry(),
                cx,
            );
            shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
            shell
        });
        shell.update(cx, |shell, cx| {
            assert!(!shell.running_work_requires_confirmation(cx));
            shell.open_view_in_zone(ZonePosition::Bottom, ViewId::new(id::VIEW_TERMINAL), cx);
            let tab = shell
                .shell
                .layout
                .placements()
                .into_iter()
                .find(|(tab, _)| {
                    tab.view_id()
                        .is_some_and(|v| v.as_str() == id::VIEW_TERMINAL)
                })
                .unwrap()
                .0;
            shell.shell.layout.set_tab_pinned(&tab, true);
            assert!(shell.running_work_requires_confirmation(cx));
            lifecycle.borrow_mut().requires_confirmation = false;
            assert!(!shell.running_work_requires_confirmation(cx));
        });
    });
}

#[gpui::test]
fn closing_running_resource_can_be_cancelled(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle {
        requires_confirmation: true,
        ..Default::default()
    }));
    let window = cx.add_window(|_, cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
        shell
    });
    let (panel, tab, cancel, confirm) = window
        .update(cx, |shell, window, cx| {
            shell.open_view_in_zone(ZonePosition::Bottom, ViewId::new(id::VIEW_TERMINAL), cx);
            let (tab, panel) = shell
                .shell
                .layout
                .placements()
                .into_iter()
                .find(|(tab, _)| {
                    tab.view_id()
                        .is_some_and(|view| view.as_str() == id::VIEW_TERMINAL)
                })
                .unwrap();
            let labels = (
                shell.t("tab.close-resource.cancel"),
                shell.t("tab.close-resource.confirm"),
            );
            shell.close_tab_in_panel(panel.clone(), ZonePosition::Bottom, tab.clone(), window, cx);
            (panel, tab, labels.0, labels.1)
        })
        .unwrap();
    cx.simulate_prompt_answer(&cancel);
    cx.run_until_parked();
    assert!(
        window
            .read_with(cx, |shell, _| shell
                .shell
                .layout
                .panel_for_tab(&tab)
                .is_some())
            .unwrap()
    );
    assert!(lifecycle.borrow().closed.is_empty());

    window
        .update(cx, |shell, window, cx| {
            shell.close_tab_in_panel(panel.clone(), ZonePosition::Bottom, tab.clone(), window, cx);
        })
        .unwrap();
    cx.simulate_prompt_answer(&confirm);
    cx.run_until_parked();
    assert!(
        window
            .read_with(cx, |shell, _| shell
                .shell
                .layout
                .panel_for_tab(&tab)
                .is_none())
            .unwrap()
    );
    assert_eq!(lifecycle.borrow().closed, vec![tab.instance_id()]);
}
