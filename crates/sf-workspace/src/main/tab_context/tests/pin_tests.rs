use super::*;

#[gpui::test]
fn right_click_pin_protects_tab_from_close_all(cx: &mut TestAppContext) {
    let (shell, visual) = cx.add_window_view(|_, cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
        let editor = cx.new(|_| Empty);
        Shell::new(
            editor.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        )
    });
    let pinned = PanelTab::tool(id::VIEW_FILES);
    let other = PanelTab::tool("test.other");
    let hidden = PanelTab::tool("test.hidden");
    let panel = shell.update(visual, |shell, _| {
        let panel = shell
            .shell
            .layout
            .open_tab(ZonePosition::Left, other.clone())
            .unwrap();
        shell
            .shell
            .layout
            .open_tab(ZonePosition::Left, hidden.clone())
            .unwrap();
        shell.shell.hidden_views.insert(hidden.instance_id());
        panel
    });
    assert_eq!(panel.as_str(), "panel-2");
    let closed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let observed = closed.clone();
    let _subscription = visual.update(|_, cx| {
        cx.subscribe(&shell, move |_, event, _| {
            if let UiCommand::CloseTabs(tabs) = event {
                *observed.borrow_mut() = tabs.clone();
            }
        })
    });
    draw(visual);
    let tab = visual.debug_bounds("panel-tab-panel-2-0").unwrap();
    visual.simulate_mouse_down(tab.center(), MouseButton::Right, Modifiers::none());
    visual.simulate_mouse_up(tab.center(), MouseButton::Right, Modifiers::none());
    draw(visual);
    let pin = visual.debug_bounds("tab.context.pin").unwrap();
    visual.simulate_click(pin.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert!(shell.shell.layout.tab_is_pinned(&pinned))
    });
    visual.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.close_tab_in_panel(
                panel.clone(),
                ZonePosition::Left,
                pinned.clone(),
                window,
                cx,
            )
        })
    });
    shell.read_with(visual, |shell, _| {
        assert!(shell.shell.layout.tab_is_pinned(&pinned))
    });
    draw(visual);
    let tab = visual.debug_bounds("panel-tab-panel-2-0").unwrap();
    visual.simulate_mouse_down(tab.center(), MouseButton::Right, Modifiers::none());
    visual.simulate_mouse_up(tab.center(), MouseButton::Right, Modifiers::none());
    draw(visual);
    let close_all = visual.debug_bounds("tab.context.close-all").unwrap();
    visual.simulate_click(close_all.center(), Modifiers::none());
    assert_eq!(*closed.borrow(), vec![other]);
    draw(visual);
    let tab = visual.debug_bounds("panel-tab-panel-2-0").unwrap();
    visual.simulate_mouse_down(tab.center(), MouseButton::Right, Modifiers::none());
    visual.simulate_mouse_up(tab.center(), MouseButton::Right, Modifiers::none());
    draw(visual);
    let unpin = visual.debug_bounds("tab.context.unpin").unwrap();
    visual.simulate_click(unpin.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert!(!shell.shell.layout.tab_is_pinned(&pinned))
    });
    shell.update(visual, |shell, cx| {
        shell.set_tab_mutations_blocked(true, cx)
    });
    draw(visual);
    let tab = visual.debug_bounds("panel-tab-panel-2-0").unwrap();
    visual.simulate_mouse_down(tab.center(), MouseButton::Right, Modifiers::none());
    shell.read_with(visual, |shell, _| assert!(shell.tab_context.is_none()));
}
