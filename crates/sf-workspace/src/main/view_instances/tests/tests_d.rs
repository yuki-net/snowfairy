use super::*;

/// 2つ目のタブは独立した個体になり、1つ目と同じセッションに畳まれない。
#[gpui::test]
fn opening_the_same_declared_view_twice_creates_two_instances(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let shell = cx.new(|cx| {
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
    shell.update(cx, |shell, cx| {
        let view = ViewId::new(id::VIEW_TERMINAL);
        shell.open_view_in_zone(ZonePosition::Bottom, view.clone(), cx);
        shell.open_view_in_zone(ZonePosition::Bottom, view, cx);
        let instances = shell
            .shell
            .layout
            .placements()
            .into_iter()
            .filter(|(tab, _)| {
                tab.view_id()
                    .is_some_and(|view| view.as_str() == id::VIEW_TERMINAL)
            })
            .map(|(tab, _)| tab.instance_id())
            .collect::<Vec<_>>();
        assert_eq!(instances.len(), 2, "開くたびにタブが増える");
        assert_ne!(instances[0], instances[1], "タブは別の個体");
        assert_eq!(lifecycle.borrow().created.len(), 2);
    });
}

/// タブを閉じると、その個体だけを所有者へ終了として伝える。
#[gpui::test]
fn closing_one_tab_only_deactivates_that_instance(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let shell = cx.new(|cx| {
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
    shell.update(cx, |shell, cx| {
        let view = ViewId::new(id::VIEW_TERMINAL);
        shell.open_view_in_zone(ZonePosition::Bottom, view.clone(), cx);
        shell.open_view_in_zone(ZonePosition::Bottom, view, cx);
        let tabs = shell
            .shell
            .layout
            .placements()
            .into_iter()
            .filter(|(tab, _)| {
                tab.view_id()
                    .is_some_and(|view| view.as_str() == id::VIEW_TERMINAL)
            })
            .map(|(tab, _)| tab)
            .collect::<Vec<_>>();
        let (first, second) = (tabs[0].instance_id(), tabs[1].instance_id());
        let panel = shell.shell.layout.panel_for_tab(&tabs[0]).unwrap();
        shell.close_tool_tab(&panel, &tabs[0], cx);
        assert_eq!(lifecycle.borrow().closed, vec![first.clone()]);
        assert!(
            shell.feature_registry.instance_view(&second).is_some(),
            "閉じていないタブの個体は残る"
        );
    });
}

/// 機能からの Resource 差し替え要求は、個体IDを変えずにタブへ反映する。
#[gpui::test]
fn a_resource_request_rebinds_the_tab_without_changing_the_instance(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let shell = cx.new(|cx| {
        let document = cx.new(|_| Empty);
        Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        )
    });
    shell.update(cx, |shell, _| {
        let view = ViewId::new(id::VIEW_TERMINAL);
        let instance = ViewInstanceId::new("terminal:one");
        let tab = shell.new_tab_for(&view, instance.clone(), None);
        shell
            .shell
            .layout
            .open_tab(ZonePosition::Bottom, tab.clone())
            .unwrap();
        let before = tab.instance_id();
        shell.rebind_tab_resource(&instance, Some("terminal-a".to_owned()));
        let bound = shell
            .shell
            .layout
            .placements()
            .into_iter()
            .find(|(tab, _)| tab.instance_id() == instance)
            .map(|(tab, _)| tab)
            .unwrap();
        assert_eq!(bound.instance_id(), before);
        assert_eq!(bound.resource(), Some("terminal-a"));
    });
}

/// タブが Layout から消えただけでは Session を終了しない。
///
/// Task 切替や Layout の置き換えは detach であり、終了は明示的な close だけが行う。
#[gpui::test]
fn a_disappearing_tab_is_released_without_terminating_the_session(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let lifecycle = Rc::new(RefCell::new(RecordingLifecycle::default()));
    let shell = cx.new(|cx| {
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
    shell.update(cx, |shell, cx| {
        let view = ViewId::new(id::VIEW_TERMINAL);
        shell.open_view_in_zone(ZonePosition::Bottom, view, cx);
        let tab = shell
            .shell
            .layout
            .placements()
            .into_iter()
            .find(|(tab, _)| {
                tab.view_id()
                    .is_some_and(|view| view.as_str() == id::VIEW_TERMINAL)
            })
            .map(|(tab, _)| tab)
            .unwrap();
        let instance = tab.instance_id();
        let panel = shell.shell.layout.panel_for_tab(&tab).unwrap();
        shell
            .shell
            .layout
            .remove_tab(&panel, &tab, sf_ui_kit::time::Instant::now());
        shell.refresh_feature_activation(cx);
        assert_eq!(lifecycle.borrow().closed, Vec::<ViewInstanceId>::new());
        assert_eq!(lifecycle.borrow().released, vec![instance]);
    });
}
