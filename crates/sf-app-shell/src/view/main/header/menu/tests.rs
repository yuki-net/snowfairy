use super::*;
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};

struct Empty;
impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn setup(cx: &mut TestAppContext) -> (gpui::Entity<Shell>, &mut VisualTestContext) {
    cx.add_window_view(|_, cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
        let document = cx.new(|_| Empty);
        Shell::new(
            document.into(),
            HashMap::new(),
            crate::test_support::registry(),
            cx,
        )
    })
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

#[gpui::test]
fn header_popup_is_button_anchored_and_same_trigger_toggles_closed(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    draw(visual);
    let trigger = visual.debug_bounds("header-menu-trigger").unwrap();
    for click in [
        trigger.origin + point(px(3.), px(3.)),
        trigger.bottom_right() - point(px(3.), px(3.)),
    ] {
        visual.simulate_click(click, Modifiers::none());
        draw(visual);
        let menu = visual.debug_bounds("header-menu-panel").unwrap();
        assert_eq!(menu.left(), trigger.left());
        assert_eq!(menu.top(), trigger.bottom() + tokens::popup_gap::ATTACHED);
        visual.simulate_click(click, Modifiers::none());
        shell.read_with(visual, |shell, _| assert!(!shell.shell.header_menu_open));
        draw(visual);
        // debug_boundsは過去のselectorを保持するため、閉じた後の操作で状態を確認する。
        visual.simulate_click(point(px(600.), px(500.)), Modifiers::none());
        shell.read_with(visual, |shell, _| assert!(!shell.shell.header_menu_open));
    }
}

#[gpui::test]
fn submenu_follows_its_row_and_blank_space_outside_the_cascade_dismisses(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    draw(visual);
    let trigger = visual.debug_bounds("header-menu-trigger").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let row = visual.debug_bounds("header-menu-root-Window").unwrap();
    visual.simulate_mouse_move(row.center(), None, Modifiers::none());
    draw(visual);
    let submenu = visual.debug_bounds("header-submenu-Window").unwrap();
    assert_eq!(submenu.top(), row.top() - px(4.));
    assert_eq!(submenu.left(), row.right() + px(4.));
    let outside = point(submenu.center().x, row.top() - px(16.));
    visual.simulate_click(outside, Modifiers::none());
    shell.read_with(visual, |shell, _| assert!(!shell.shell.header_menu_open));
}

#[gpui::test]
fn submenu_click_reaches_the_action_and_file_menu_is_not_truncated(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let observed = calls.clone();
    let _subscription = visual.update(|_, cx| {
        cx.subscribe(&shell, move |_, event, _| {
            if matches!(event, UiCommand::CloseWindow) {
                observed.set(observed.get() + 1);
            }
        })
    });
    draw(visual);
    let trigger = visual.debug_bounds("header-menu-trigger").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let row = visual.debug_bounds("header-menu-root-File").unwrap();
    visual.simulate_mouse_move(row.center(), None, Modifiers::none());
    draw(visual);
    let submenu = visual.debug_bounds("header-submenu-File").unwrap();
    let close = visual
        .debug_bounds("header-menu-item-close-window")
        .unwrap();
    assert!(close.bottom() <= submenu.bottom());
    let save_as = visual.debug_bounds("header-menu-item-save-as").unwrap();
    let new_file = visual.debug_bounds("header-menu-item-new-file").unwrap();
    assert!(new_file.top() > save_as.bottom());
    visual.simulate_click(close.center(), Modifiers::none());
    assert_eq!(calls.get(), 1);
    shell.read_with(visual, |shell, _| assert!(!shell.shell.header_menu_open));
}

#[gpui::test]
fn settings_uses_the_same_trigger_and_outside_dismissal(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    draw(visual);
    let trigger = visual.debug_bounds("settings-menu-trigger").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let menu = visual.debug_bounds("settings-menu-panel").unwrap();
    let viewport = visual.update(|window, _| window.viewport_size());
    // ボタン左端を起点とし、右にはみ出す分だけWindow端の内側へ寄せる。
    assert_eq!(
        menu.left(),
        trigger
            .left()
            .min(viewport.width - menu.size.width - px(8.))
    );
    assert!(menu.right() <= viewport.width - px(8.));
    assert!(menu.left() >= px(8.));
    assert_eq!(menu.top(), trigger.bottom() + tokens::popup_gap::ATTACHED);
    assert_eq!(
        visual.debug_bounds("dock-frame").unwrap().top(),
        tokens::size::TITLE_BAR_HEIGHT
    );
    visual.simulate_click(trigger.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| assert!(!shell.shell.settings_menu_open));
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    visual.simulate_click(point(px(600.), px(500.)), Modifiers::none());
    shell.read_with(visual, |shell, _| assert!(!shell.shell.settings_menu_open));
}

#[gpui::test]
fn escape_dismisses_and_switching_triggers_closes_the_other_popup(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    draw(visual);
    let menu = visual.debug_bounds("header-menu-trigger").unwrap();
    let settings = visual.debug_bounds("settings-menu-trigger").unwrap();
    visual.simulate_click(menu.center(), Modifiers::none());
    visual.simulate_click(settings.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert!(!shell.shell.header_menu_open);
        assert!(shell.shell.settings_menu_open);
    });
    visual.simulate_click(menu.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert!(shell.shell.header_menu_open);
        assert!(!shell.shell.settings_menu_open);
    });
    let workspace = visual.debug_bounds("workspace-menu-trigger").unwrap();
    visual.simulate_click(workspace.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert!(!shell.shell.header_menu_open);
        assert!(!shell.shell.settings_menu_open);
        assert!(shell.shell.workspace_menu_open);
    });
    visual.simulate_click(settings.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert!(!shell.shell.workspace_menu_open);
        assert!(shell.shell.settings_menu_open);
    });
    visual.simulate_keystrokes("escape");
    shell.read_with(visual, |shell, _| assert!(!shell.shell.settings_menu_open));
}
#[gpui::test]
fn workspace_menu_opens_recent_and_dismisses(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let recent = std::path::PathBuf::from("example-project");
    shell.update(visual, |shell, _| {
        shell.session.recent_workspaces = vec![recent.clone(), recent.clone()];
    });
    let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
    let observed = opened.clone();
    let _subscription = visual.update(|_, cx| {
        cx.subscribe(&shell, move |_, command, _| {
            if let UiCommand::OpenRecent(path) = command {
                *observed.borrow_mut() = Some(path.clone());
            }
        })
    });
    draw(visual);
    let trigger = visual.debug_bounds("workspace-menu-trigger").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let menu = visual.debug_bounds("workspace-menu-panel").unwrap();
    assert_eq!(menu.top(), trigger.bottom() + tokens::popup_gap::ATTACHED);
    visual.simulate_click(trigger.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| assert!(!shell.shell.workspace_menu_open));
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let row = visual.debug_bounds("workspace-menu-recent-0").unwrap();
    visual.simulate_click(row.center(), Modifiers::none());
    assert_eq!(*opened.borrow(), Some(recent));
    shell.read_with(visual, |shell, _| assert!(!shell.shell.workspace_menu_open));
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    visual.simulate_click(point(px(600.), px(500.)), Modifiers::none());
    shell.read_with(visual, |shell, _| assert!(!shell.shell.workspace_menu_open));
}
#[gpui::test]
fn workspace_menu_lists_switch_candidates_only_when_the_connection_allows_it(
    cx: &mut TestAppContext,
) {
    let (shell, visual) = setup(cx);
    let switched = std::rc::Rc::new(std::cell::RefCell::new(None));
    let observed = switched.clone();
    let _subscription = visual.update(|_, cx| {
        cx.subscribe(&shell, move |_, command, _| {
            if let UiCommand::SwitchWorkspace(workspace) = command {
                *observed.borrow_mut() = Some(workspace.clone());
            }
        })
    });
    let connection = |can_switch| crate::ConnectionIdentity {
        host_name: Some("Host".into()),
        workspace_name: Some("A".into()),
        workspace_id: Some("a".into()),
        can_switch,
        workspaces: vec![
            crate::WorkspaceOption {
                id: "a".into(),
                name: "A".into(),
            },
            crate::WorkspaceOption {
                id: "b".into(),
                name: "B".into(),
            },
        ],
        ..Default::default()
    };
    shell.update(visual, |shell, _| {
        shell.session.connection = Some(connection(false));
    });
    draw(visual);
    let trigger = visual.debug_bounds("workspace-menu-trigger").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    assert!(
        visual.debug_bounds("workspace-menu-switch-0").is_none(),
        "切替できない接続では候補を表示しない"
    );
    assert!(
        visual.debug_bounds("workspace-menu-connection").is_none(),
        "接続の表示は設定メニューへ移した"
    );
    assert!(
        visual.debug_bounds("workspace-menu-host").is_none(),
        "接続の入口は設定にだけ置く"
    );
    visual.simulate_click(trigger.center(), Modifiers::none());
    shell.update(visual, |shell, _| {
        shell.session.connection = Some(connection(true));
    });
    draw(visual);
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let target = visual.debug_bounds("workspace-menu-switch-1").unwrap();
    visual.simulate_click(target.center(), Modifiers::none());
    assert_eq!(*switched.borrow(), Some("b".to_owned()));
    shell.read_with(visual, |shell, _| assert!(!shell.shell.workspace_menu_open));
}

#[gpui::test]
fn settings_menu_lists_settings_keymap_plugins_and_the_connection_host(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    // 接続中は Host 名と接続先を同じ行へ出す。値の整形は sf-app-shell で試験する。
    shell.update(visual, |shell, _| {
        shell.session.connection = Some(crate::ConnectionIdentity {
            host_name: Some("Local Host".into()),
            address: Some("127.0.0.1:4757".into()),
            ..Default::default()
        });
    });
    draw(visual);
    let trigger = visual.debug_bounds("settings-menu-trigger").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::none());
    draw(visual);
    let settings = visual.debug_bounds("settings-menu-settings").unwrap();
    let keymap = visual.debug_bounds("settings-menu-keymap").unwrap();
    let plugins = visual.debug_bounds("settings-menu-plugins").unwrap();
    let connection = visual.debug_bounds("settings-menu-connection").unwrap();
    assert!(settings.top() < keymap.top());
    assert!(keymap.top() < plugins.top());
    assert!(plugins.top() < connection.top());
    assert!(visual.debug_bounds("settings-menu-theme").is_none());
}
