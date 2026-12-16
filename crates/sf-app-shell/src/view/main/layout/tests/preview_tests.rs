use super::*;

#[gpui::test]
fn preview_rectangle_matches_the_committed_gpui_panel(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        sf_ui_kit::theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    let window = cx.add_window(|_, cx| {
        let document = cx.new(|_| Empty);
        let shell = cx.new(|cx| {
            Shell::new(
                document.into(),
                HashMap::new(),
                crate::test_support::registry(),
                cx,
            )
        });
        shell.update(cx, |shell, _| {
            shell
                .shell
                .layout
                .open_tab(ZonePosition::Left, PanelTab::tool("a"))
                .unwrap();
            shell
                .shell
                .layout
                .open_tab(ZonePosition::Left, PanelTab::tool("b"))
                .unwrap();
        });
        Fixture {
            shell,
            size: (900.0, 600.0),
        }
    });
    let shell = window
        .update(cx, |fixture, _, _| fixture.shell.clone())
        .unwrap();
    let (target, expected) = shell.update(cx, |shell, _| {
        let tab = PanelTab::tool("b");
        let source = shell.shell.layout.find_tab(&tab).unwrap();
        let drop = PanelDrop::Edge {
            panel: source.clone(),
            edge: PanelEdge::Right,
        };
        let now = sf_ui_kit::time::Instant::now();
        let (preview, id) = shell
            .shell
            .layout
            .preview_drop(&source, &tab, &drop, (900.0, 600.0), now)
            .unwrap();
        let geometry = crate::model::dock_geometry::DockGeometry::single_zone(
            &preview,
            ZonePosition::Left,
            (900.0, 600.0),
        );
        let rect = geometry.panels[&id];
        let rect = (rect.x, rect.y, rect.width, rect.height);
        assert_eq!(
            shell
                .shell
                .layout
                .drop_tab(&source, &tab, &drop, (900.0, 600.0), now),
            Ok(id.clone())
        );
        (id, rect)
    });
    window.update(cx, |_, window, _| window.refresh()).unwrap();
    cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear();
    })
    .unwrap();
    let actual = shell.read_with(cx, |shell, _| shell.panel_bounds.borrow()[&target]);
    assert!(
        (f32::from(actual.origin.x) - expected.0).abs() < 1.0,
        "actual={actual:?} expected={expected:?}"
    );
    assert!((f32::from(actual.origin.y) - expected.1).abs() < 1.0);
    assert!((f32::from(actual.size.width) - expected.2).abs() < 1.0);
    assert!((f32::from(actual.size.height) - expected.3).abs() < 1.0);
}
