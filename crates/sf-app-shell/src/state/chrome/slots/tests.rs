use super::*;

#[test]
fn default_slots_use_declared_surfaces_and_widgets() {
    let chrome = ChromeState::default();
    let top = chrome.slots(ChromeSurface::TopBar, ChromeRegion::Start);
    assert!(top.iter().any(|slot| slot.id == "chrome.header-menu"));
    let bottom = chrome.slots(ChromeSurface::BottomBar, ChromeRegion::Start);
    assert!(bottom.iter().any(|slot| slot.id == "chrome.breadcrumb"));
    assert!(
        top.iter()
            .all(|slot| slot.source.kind()
                == sf_protocol::extension_ui::ChromeSlotSourceKind::Command)
    );
    assert!(chrome.hidden_slots().is_empty());
}

#[test]
fn moving_and_hiding_slots_materializes_a_stable_order() {
    let mut chrome = ChromeState::default();
    assert!(chrome.move_slot(
        "chrome.open-search",
        ChromeSurface::BottomBar,
        ChromeRegion::End,
        Some("chrome.line-ending"),
    ));
    let end = chrome.slots(ChromeSurface::BottomBar, ChromeRegion::End);
    let search = end
        .iter()
        .position(|slot| slot.id == "chrome.open-search")
        .unwrap();
    let line = end
        .iter()
        .position(|slot| slot.id == "chrome.line-ending")
        .unwrap();
    assert!(search + 1 == line, "{end:?}");
    assert!(chrome.set_slot_hidden("chrome.status", true));
    assert!(
        chrome
            .hidden_slots()
            .iter()
            .any(|slot| slot.id == "chrome.status")
    );
    assert!(
        chrome
            .slots(ChromeSurface::BottomBar, ChromeRegion::Center)
            .is_empty()
    );
    assert!(chrome.show_slot_at_default("chrome.status"));
    assert!(
        chrome
            .slots(ChromeSurface::BottomBar, ChromeRegion::Center)
            .iter()
            .any(|slot| slot.id == "chrome.status")
    );
}

#[test]
fn custom_shortcuts_are_placed_on_the_selected_surface() {
    let mut chrome = ChromeState::default();
    let id = chrome
        .add_custom_shortcut(
            "command.save-document".into(),
            None,
            "snowfairy.command.save-document".into(),
            "save".into(),
            ChromeSurface::TopBar,
        )
        .unwrap();
    assert!(
        chrome
            .slots(ChromeSurface::TopBar, ChromeRegion::End)
            .iter()
            .all(|slot| slot.id != id),
        "picked shortcut waits in the palette until placed"
    );
    assert!(chrome.place_slot(&id, ChromeSurface::TopBar, ChromeRegion::End, None));
    let top = chrome.slots(ChromeSurface::TopBar, ChromeRegion::End);
    assert!(top.iter().any(|slot| slot.id == id));
    assert_eq!(chrome.custom_shortcuts().len(), 1);
    assert!(chrome.remove_custom_shortcut(&id));
    assert!(chrome.custom_shortcuts().is_empty());
    assert!(
        chrome
            .slots(ChromeSurface::TopBar, ChromeRegion::End)
            .iter()
            .all(|slot| slot.id != id)
    );
    assert!(!chrome.remove_custom_shortcut(&id));
}

#[test]
fn legacy_top_items_order_is_migrated_on_restore() {
    let layout = sf_protocol::extension_ui::ChromeLayout {
        legacy_top_items: vec![
            "snowfairy.command.open-notifications".into(),
            "snowfairy.command.open-quick-search".into(),
        ],
        ..Default::default()
    };
    let mut chrome = ChromeState::default();
    chrome.restore_layout(layout);
    let end = chrome.slots(ChromeSurface::TopBar, ChromeRegion::End);
    assert_eq!(
        end.iter().map(|slot| slot.id.as_str()).collect::<Vec<_>>(),
        [
            "chrome.open-notifications",
            "chrome.open-search",
            "chrome.open-settings-menu"
        ]
    );
}

#[test]
fn tab_display_cycles_and_sidebar_columns_toggle() {
    let mut chrome = ChromeState::default();
    assert_eq!(chrome.tab_display(), TabDisplay::Default);
    assert_eq!(chrome.cycle_tab_display(), TabDisplay::Text);
    assert_eq!(chrome.cycle_tab_display(), TabDisplay::Icon);
    assert_eq!(chrome.cycle_tab_display(), TabDisplay::Both);
    assert_eq!(chrome.cycle_tab_display(), TabDisplay::Default);
    assert_eq!(chrome.sidebar_columns(), SidebarColumns::One);
    assert_eq!(chrome.toggle_sidebar_columns(), SidebarColumns::Two);
    assert_eq!(chrome.toggle_sidebar_columns(), SidebarColumns::One);
}
