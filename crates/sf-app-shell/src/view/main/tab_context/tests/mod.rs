use super::*;
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};

struct Empty;
impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

fn setup(cx: &mut TestAppContext) -> (gpui::Entity<Shell>, &mut VisualTestContext) {
    cx.add_window_view(|_, cx| {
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
    })
}

fn show_context(
    shell: &gpui::Entity<Shell>,
    visual: &mut VisualTestContext,
    position: ZonePosition,
    panel: PanelId,
    tab: PanelTab,
) {
    shell.update(visual, |shell, _| {
        // 開いた直後のZoneはアニメーション中で幅が0に近いため、検証では遷移を完了させる。
        shell.shell.layout.finish_due_closes(
            sf_ui_kit::time::Instant::now()
                + crate::model::panel_transition::PANEL_ANIMATION_DURATION,
        );
        shell.tab_context = Some((panel, tab, point(px(400.0), px(200.0))));
    });
    draw(visual);
    // 実際のZone寸法は描画で決まるため、分割確定に使う寸法を描画後に固定する。
    shell.update(visual, |shell, _| {
        shell.zone_bounds.borrow_mut().insert(
            position,
            gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
        );
    });
}

fn zone_panels(shell: &Shell, position: ZonePosition) -> Vec<PanelId> {
    shell
        .shell
        .layout
        .panel_ids()
        .into_iter()
        .filter(|id| shell.shell.layout.zone_for_panel(id) == Some(position))
        .collect()
}

#[gpui::test]
fn split_horizontal_moves_the_tab_into_a_second_panel(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let (panel, moved) = shell.update(visual, |shell, _| {
        let panel = shell
            .shell
            .layout
            .first_panel_in_zone(ZonePosition::Left)
            .unwrap();
        shell
            .shell
            .layout
            .open_tab(ZonePosition::Left, PanelTab::tool("test.other"))
            .unwrap();
        shell.zone_bounds.borrow_mut().insert(
            ZonePosition::Left,
            gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
        );
        let moved = shell.shell.layout.panel(&panel).unwrap().tabs[0].clone();
        (panel, moved)
    });
    show_context(
        &shell,
        visual,
        ZonePosition::Left,
        panel.clone(),
        moved.clone(),
    );
    let split = visual.debug_bounds("tab.context.split-horizontal").unwrap();
    visual.simulate_click(split.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        let panels = zone_panels(shell, ZonePosition::Left);
        assert_eq!(panels.len(), 2);
        let destination = shell.shell.layout.panel_for_tab(&moved).unwrap();
        assert_eq!(destination, panels[1], "Left zone grows to the right");
        assert_eq!(shell.shell.layout.panel(&panel).unwrap().tabs.len(), 1);
        assert_eq!(shell.shell.focused_panel, Some(destination));
        assert!(shell.shell.layout.valid());
    });
}

#[gpui::test]
fn split_horizontal_menu_uses_the_right_zone_growth_edge(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let (panel, moved) = shell.update(visual, |shell, _| {
        let panel = shell
            .shell
            .layout
            .open_tab(ZonePosition::Right, PanelTab::tool("test.right"))
            .unwrap();
        shell
            .shell
            .layout
            .open_tab(ZonePosition::Right, PanelTab::tool("test.right.other"))
            .unwrap();
        shell.zone_bounds.borrow_mut().insert(
            ZonePosition::Right,
            gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
        );
        let moved = shell.shell.layout.panel(&panel).unwrap().tabs[0].clone();
        assert!(
            shell.shell.layout.can_split_tab(&panel, &moved),
            "Right split must be possible before the menu click"
        );
        (panel, moved)
    });
    show_context(
        &shell,
        visual,
        ZonePosition::Right,
        panel.clone(),
        moved.clone(),
    );
    let split = visual.debug_bounds("tab.context.split-horizontal").unwrap();
    visual.simulate_click(split.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        let panels = zone_panels(shell, ZonePosition::Right);
        assert_eq!(panels.len(), 2);
        let destination = shell.shell.layout.panel_for_tab(&moved).unwrap();
        assert_eq!(destination, panels[0], "Right zone grows toward Main");
        assert_eq!(panels[1], panel);
        assert!(shell.shell.layout.valid());
    });
}

#[gpui::test]
fn split_vertical_menu_uses_the_bottom_zone_growth_edge(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let (panel, moved) = shell.update(visual, |shell, _| {
        let panel = shell
            .shell
            .layout
            .open_tab(ZonePosition::Bottom, PanelTab::tool("test.bottom"))
            .unwrap();
        shell
            .shell
            .layout
            .open_tab(ZonePosition::Bottom, PanelTab::tool("test.bottom.other"))
            .unwrap();
        shell.zone_bounds.borrow_mut().insert(
            ZonePosition::Bottom,
            gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
        );
        let moved = shell.shell.layout.panel(&panel).unwrap().tabs[0].clone();
        (panel, moved)
    });
    show_context(
        &shell,
        visual,
        ZonePosition::Bottom,
        panel.clone(),
        moved.clone(),
    );
    let split = visual.debug_bounds("tab.context.split-vertical").unwrap();
    visual.simulate_click(split.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        let panels = zone_panels(shell, ZonePosition::Bottom);
        assert_eq!(panels.len(), 2);
        let destination = shell.shell.layout.panel_for_tab(&moved).unwrap();
        assert_eq!(destination, panels[0], "Bottom zone grows toward Main");
        assert_eq!(panels[1], panel);
        assert!(shell.shell.layout.valid());
    });
}

#[gpui::test]
fn split_menu_stays_inactive_without_another_tab(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let (panel, tab) = shell.update(visual, |shell, _| {
        let panel = shell
            .shell
            .layout
            .first_panel_in_zone(ZonePosition::Left)
            .unwrap();
        shell.zone_bounds.borrow_mut().insert(
            ZonePosition::Left,
            gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
        );
        // 1タブだけのPanelは分割しても移動元が空になるため無効。
        let tab = shell.shell.layout.panel(&panel).unwrap().tabs[0].clone();
        assert!(!shell.shell.layout.can_split_tab(&panel, &tab));
        (panel, tab)
    });
    show_context(&shell, visual, ZonePosition::Left, panel, tab);
    let split = visual.debug_bounds("tab.context.split-horizontal").unwrap();
    visual.simulate_click(split.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert_eq!(zone_panels(shell, ZonePosition::Left).len(), 1);
    });
}

#[gpui::test]
fn split_menu_stays_inactive_at_the_three_panel_limit(cx: &mut TestAppContext) {
    let (shell, visual) = setup(cx);
    let (panel, tab) = shell.update(visual, |shell, _| {
        let first = shell
            .shell
            .layout
            .first_panel_in_zone(ZonePosition::Left)
            .unwrap();
        let now = sf_ui_kit::time::Instant::now();
        for index in 0..3 {
            shell
                .shell
                .layout
                .open_tab(ZonePosition::Left, PanelTab::tool(format!("test.{index}")))
                .unwrap();
        }
        for _ in 0..2 {
            let tab = shell.shell.layout.panel(&first).unwrap().tabs[1].clone();
            let target = shell.shell.layout.growth_panel(ZonePosition::Left).unwrap();
            shell
                .shell
                .layout
                .drop_tab(
                    &first,
                    &tab,
                    &PanelDrop::Edge {
                        panel: target,
                        edge: PanelEdge::Right,
                    },
                    (900.0, 600.0),
                    now,
                )
                .unwrap();
        }
        let growth = shell.shell.layout.growth_panel(ZonePosition::Left).unwrap();
        let extra = PanelTab::tool("test.extra");
        assert!(
            shell
                .shell
                .layout
                .insert_tab_in_panel(&growth, extra, false)
        );
        shell.zone_bounds.borrow_mut().insert(
            ZonePosition::Left,
            gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
        );
        let tab = shell.shell.layout.panel(&growth).unwrap().tabs[0].clone();
        assert!(!shell.shell.layout.can_split_tab(&growth, &tab));
        (growth, tab)
    });
    show_context(&shell, visual, ZonePosition::Left, panel, tab);
    let before = shell.read_with(visual, |shell, _| shell.shell.layout.capture());
    let split = visual.debug_bounds("tab.context.split-horizontal").unwrap();
    visual.simulate_click(split.center(), Modifiers::none());
    shell.read_with(visual, |shell, _| {
        assert_eq!(zone_panels(shell, ZonePosition::Left).len(), 3);
        assert_eq!(shell.shell.layout.capture(), before);
    });
}

mod pin_tests;
