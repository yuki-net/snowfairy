use super::*;

#[gpui::test]
fn declared_view_rekeys_existing_instance_and_preserves_resource(cx: &mut gpui::TestAppContext) {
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
            shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
            shell
        });
        shell.update(cx, |shell, cx| {
            let old = ViewId::new(id::VIEW_TERMINAL);
            let new = ViewId::new("example.extension.view");
            shell.open_view_in_zone(ZonePosition::Bottom, old.clone(), cx);
            let tab = shell
                .shell
                .layout
                .placements()
                .into_iter()
                .find(|(tab, _)| tab.view_id() == Some(&old))
                .unwrap()
                .0;
            let instance = tab.instance_id();
            shell.rebind_tab_resource(&instance, Some("session".into()));
            let tab = shell
                .shell
                .layout
                .placements()
                .into_iter()
                .find(|(tab, _)| tab.instance_id() == instance)
                .unwrap()
                .0;
            shell.shell.layout.set_tab_pinned(&tab, true);
            let created = lifecycle.borrow().created.len();
            assert!(shell.rekey_extension_view(&old, &new, cx));
            let tab = shell
                .shell
                .layout
                .placements()
                .into_iter()
                .find(|(tab, _)| tab.instance_id() == instance)
                .unwrap()
                .0;
            assert_eq!(tab.view_id(), Some(&new));
            assert_eq!(tab.resource(), Some("session"));
            assert!(shell.shell.layout.tab_is_pinned(&tab));
            assert_eq!(lifecycle.borrow().created.len(), created);
            assert!(lifecycle.borrow().closed.is_empty());
            assert_eq!(shell.feature_registry.resolve_view(&old), new);
            assert!(!shell.rekey_extension_view(&new, &ViewId::new(id::VIEW_FILES), cx));
            assert_eq!(tab.view_id(), Some(&new));
        });
    });
}

#[gpui::test]
fn declared_command_opens_tabs_only_while_view_is_available(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let window = cx.add_window(|_, cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
        shell.set_extension_view_command(
            ViewId::new(id::VIEW_TERMINAL),
            Some("snowfairy.terminal.open".into()),
            ZonePosition::Right,
            true,
            cx,
        );
        shell
    });
    window
        .update(cx, |shell, window, cx| {
            shell.execute_command("snowfairy.terminal.open".into(), window, cx);
            shell.execute_command("snowfairy.terminal.open".into(), window, cx);
            let count = || {
                shell
                    .shell
                    .layout
                    .placements()
                    .iter()
                    .filter(|(tab, _)| {
                        tab.view_id()
                            .is_some_and(|v| v.as_str() == id::VIEW_TERMINAL)
                    })
                    .count()
            };
            assert_eq!(count(), 2);
            assert!(
                shell
                    .shell
                    .layout
                    .placements()
                    .iter()
                    .filter(|(tab, _)| tab
                        .view_id()
                        .is_some_and(|v| v.as_str() == id::VIEW_TERMINAL))
                    .all(|(_, panel)| shell.shell.layout.zone_for_panel(panel)
                        == Some(ZonePosition::Right))
            );
            shell.set_view_available(ViewId::new(id::VIEW_TERMINAL), false, cx);
            shell.execute_command("snowfairy.terminal.open".into(), window, cx);
            assert_eq!(
                shell
                    .shell
                    .layout
                    .placements()
                    .iter()
                    .filter(|(tab, _)| tab
                        .view_id()
                        .is_some_and(|v| v.as_str() == id::VIEW_TERMINAL))
                    .count(),
                2
            );
        })
        .unwrap();
}

#[gpui::test]
fn declared_instance_policy_reuses_existing_tabs_without_closing_them(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let window = cx.add_window(|_, cx| {
        let document = cx.new(|_| Empty);
        let mut shell = Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        );
        shell.configure_view_lifecycles(lifecycle.clone(), ViewId::new(id::VIEW_TERMINAL), cx);
        shell.set_extension_view_command(
            ViewId::new(id::VIEW_TERMINAL),
            Some("example.open".into()),
            ZonePosition::Bottom,
            false,
            cx,
        );
        shell
    });
    window
        .update(cx, |shell, window, cx| {
            shell.execute_command("example.open".into(), window, cx);
            shell.execute_command("example.open".into(), window, cx);
            let count = |shell: &Shell| {
                shell
                    .shell
                    .layout
                    .placements()
                    .iter()
                    .filter(|(tab, _)| {
                        tab.view_id()
                            .is_some_and(|v| v.as_str() == id::VIEW_TERMINAL)
                    })
                    .count()
            };
            assert_eq!(count(shell), 1);
            shell.set_extension_view_command(
                ViewId::new(id::VIEW_TERMINAL),
                Some("example.open".into()),
                ZonePosition::Bottom,
                true,
                cx,
            );
            shell.execute_command("example.open".into(), window, cx);
            assert_eq!(count(shell), 2);
            let instance = shell
                .shell
                .layout
                .placements()
                .into_iter()
                .find(|(tab, _)| {
                    tab.view_id()
                        .is_some_and(|v| v.as_str() == id::VIEW_TERMINAL)
                })
                .unwrap()
                .0
                .instance_id();
            shell.rebind_tab_resource(&instance, Some("preserved-resource".into()));
            shell.set_extension_view_command(
                ViewId::new(id::VIEW_TERMINAL),
                Some("example.open".into()),
                ZonePosition::Bottom,
                false,
                cx,
            );
            shell.execute_command("example.open".into(), window, cx);
            assert_eq!(count(shell), 2);
            assert!(
                shell
                    .shell
                    .layout
                    .placements()
                    .iter()
                    .any(|(tab, _)| tab.instance_id() == instance
                        && tab.resource() == Some("preserved-resource"))
            );
            assert!(lifecycle.borrow().closed.is_empty());
        })
        .unwrap();
}
