use super::*;
struct DocumentFixture;
impl Render for DocumentFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn preview_rejects_small_panels_and_ignores_hidden_bounds(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        let document = cx.new(|_| DocumentFixture);
        let shell = cx.new(|cx| {
            Shell::new(
                document.into(),
                HashMap::new(),
                crate::test_support::registry(),
                cx,
            )
        });
        shell.update(cx, |shell, cx| {
            shell.group = Some(1.into());
            let source = shell
                .shell
                .layout
                .first_panel_in_zone(ZonePosition::Left)
                .unwrap();
            let target = shell
                .shell
                .layout
                .open_tab(ZonePosition::Right, PanelTab::tool("target"))
                .unwrap();
            let tab = shell.shell.layout.panel(&source).unwrap().tabs[0].clone();
            shell.tab_drag.begin(DraggedPanelTab {
                group: shell.group,
                source_host: shell.host,
                source_panel: source.clone(),
                tab: tab.clone(),
            });
            shell.panel_bounds.borrow_mut().insert(
                target.clone(),
                gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(50.0), px(300.0))),
            );
            shell.zone_bounds.borrow_mut().insert(
                ZonePosition::Right,
                gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(50.0), px(300.0))),
            );
            let before = shell.shell.layout.capture();
            assert!(shell.move_tab_drag(point(px(1.0), px(150.0)), None, cx));
            assert!(shell.drop_target.as_ref().unwrap().invalid);
            shell.drop_panel_tab(
                source.clone(),
                tab.clone(),
                PanelDrop::Edge {
                    panel: target.clone(),
                    edge: PanelEdge::Left,
                },
                cx,
            );
            assert_eq!(shell.shell.layout.capture(), before);
            shell.panel_bounds.borrow_mut().insert(
                target.clone(),
                gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
            );
            shell.zone_bounds.borrow_mut().insert(
                ZonePosition::Right,
                gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0))),
            );
            assert!(shell.move_tab_drag(point(px(1.0), px(300.0)), None, cx));
            assert!(!shell.drop_target.as_ref().unwrap().invalid);
            shell.shell.layout.set_panel_open(&target, false);
            shell.update_drop_target(point(px(1.0), px(300.0)));
            assert!(shell.drop_target.is_none());
        });
    });
}

#[gpui::test]
fn release_in_a_gap_clears_preview_and_a_panel_face_moves_tabs(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        let document = cx.new(|_| DocumentFixture);
        let shell = cx.new(|cx| {
            Shell::new(
                document.into(),
                HashMap::new(),
                crate::test_support::registry(),
                cx,
            )
        });
        shell.update(cx, |shell, _| {
            shell.group = Some(1.into());
            let source = shell
                .shell
                .layout
                .first_panel_in_zone(ZonePosition::Left)
                .unwrap();
            let target = shell
                .shell
                .layout
                .open_tab(ZonePosition::Main, PanelTab::tool("target"))
                .unwrap();
            let tab = shell.shell.layout.panel(&source).unwrap().tabs[0].clone();
            let drag = DraggedPanelTab {
                group: shell.group,
                source_host: shell.host,
                source_panel: source,
                tab,
            };
            let bounds =
                gpui::Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(900.0), px(600.0)));
            shell
                .panel_bounds
                .borrow_mut()
                .insert(target.clone(), bounds);
            shell
                .zone_bounds
                .borrow_mut()
                .insert(ZonePosition::Main, bounds);
            let before = shell.shell.layout.capture();
            shell.tab_drag.begin(drag.clone());
            shell.update_drop_target(point(px(450.0), px(300.0)));
            assert_eq!(
                shell.drop_target.as_ref().map(|preview| &preview.target),
                Some(&PanelDrop::Into(target.clone()))
            );
            assert!(
                shell
                    .release_tab_drag_at(point(px(950.0), px(650.0)), true)
                    .is_some()
            );
            assert!(shell.drop_target.is_none());
            assert_eq!(shell.shell.layout.capture(), before);
            shell.tab_drag.begin(drag);
            assert!(
                shell
                    .release_tab_drag_at(point(px(450.0), px(300.0)), true)
                    .is_some()
            );
            assert_eq!(
                shell.drop_target.as_ref().map(|preview| &preview.target),
                Some(&PanelDrop::Into(target))
            );
            assert_eq!(shell.shell.layout.capture(), before);
        });
    });
}
