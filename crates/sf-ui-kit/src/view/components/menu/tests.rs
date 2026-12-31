use super::*;
use crate::view::theme;
use gpui::{Context, Render, TestAppContext, VisualTestContext};

struct Fixture {
    label: SharedString,
    shortcut: Option<SharedString>,
    submenu: bool,
    padding: Pixels,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let specs = [
            MenuItemSpec {
                id: "fixed".into(),
                label: "Fixed".into(),
                shortcut: None,
                icon: None,
                enabled: true,
                selected: false,
                indent: 0,
                tree: None,
                submenu: false,
                separator_before: false,
                ..MenuItemSpec::default()
            },
            MenuItemSpec {
                id: "variable".into(),
                label: self.label.clone(),
                shortcut: self.shortcut.clone(),
                icon: None,
                enabled: true,
                selected: false,
                indent: 0,
                tree: None,
                submenu: self.submenu,
                separator_before: true,
                ..MenuItemSpec::default()
            },
        ];
        let entries = specs
            .into_iter()
            .map(|spec| MenuEntry::new(spec, cx, |row| row.into_any_element()))
            .collect();
        div().flex().flex_col().items_start().child(
            Menu::new("fixture", entries)
                .debug_selector("fit-menu")
                .padding(self.padding),
        )
    }
}

fn width(visual: &mut VisualTestContext) -> Pixels {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    visual.debug_bounds("fit-menu").unwrap().size.width
}

#[gpui::test]
fn selected_menu_uses_tab_focus_colors_and_separator_contrasts_in_both_themes(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        for id in ["snowfairy.dark", "snowfairy.white"] {
            theme::init(&sf_protocol::extension_ui::ThemeId::new(id), None, cx);
            let colors = theme::colors(cx);
            let mut spec = MenuItemSpec {
                id: "selection".into(),
                label: "Selected".into(),
                shortcut: None,
                icon: None,
                enabled: true,
                selected: true,
                indent: 0,
                tree: None,
                submenu: false,
                separator_before: false,
                ..MenuItemSpec::default()
            };
            let mut selected = menu_item(spec.clone(), true, cx);
            assert_eq!(selected.style().background, Some(colors.accent_base.into()));
            assert_eq!(
                selected.style().border_color,
                Some(gpui::rgba(0x00000000).into())
            );
            assert_ne!(colors.accent_base, colors.surface_hover);
            let mut separator = crate::view::components::separator(cx);
            assert_eq!(
                separator.style().background,
                Some(colors.border_floating.into())
            );
            assert_ne!(colors.border_floating, colors.surface_floating);
            spec.enabled = false;
            assert!(menu_item(spec, true, cx).style().background.is_none());
        }
    });
}

#[gpui::test]
fn width_tracks_longest_entry_trailing_content_padding_and_viewport(cx: &mut TestAppContext) {
    let (fixture, visual) = cx.add_window_view(|_, cx| {
        theme::init(
            &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        );
        Fixture {
            label: "Tiny".into(),
            shortcut: None,
            submenu: false,
            padding: px(4.),
        }
    });
    let short = width(visual);
    fixture.update(visual, |fixture, cx| {
        fixture.label = "A substantially longer menu label".into();
        cx.notify();
    });
    let long = width(visual);
    assert!(long > short);
    fixture.update(visual, |fixture, cx| {
        fixture.shortcut = Some("Ctrl+Shift+P".into());
        cx.notify();
    });
    let shortcut = width(visual);
    assert!(shortcut > long);
    fixture.update(visual, |fixture, cx| {
        fixture.submenu = true;
        cx.notify();
    });
    let submenu = width(visual);
    assert!(submenu > shortcut);
    fixture.update(visual, |fixture, cx| {
        fixture.padding = px(10.);
        cx.notify();
    });
    assert_eq!(width(visual) - submenu, px(12.));
    fixture.update(visual, |fixture, cx| {
        fixture.label = "Very long label ".repeat(200).into();
        cx.notify();
    });
    let viewport = visual.update(|window, _| window.viewport_size());
    assert_eq!(width(visual), viewport.width - tokens::spacing::SM * 2.);
    fixture.update(visual, |fixture, cx| {
        fixture.label = "Tiny".into();
        fixture.shortcut = None;
        fixture.submenu = false;
        fixture.padding = px(4.);
        cx.notify();
    });
    assert_eq!(width(visual), short);
}
