use super::*;

struct DocumentFixture;

impl Render for DocumentFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn fixture(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Shell>, &mut gpui::VisualTestContext) {
    fixture_with_registry(crate::test_support::registry(), cx)
}

fn fixture_with_registry(
    registry: crate::extension_ui::FeatureRegistry,
    cx: &mut gpui::TestAppContext,
) -> (gpui::Entity<Shell>, &mut gpui::VisualTestContext) {
    cx.update(|cx| {
        client_ui_kit::theme::init(
            &protocol_types::extension_ui::ThemeId::new("snowfairy.dark"),
            None,
            cx,
        )
    });
    cx.add_window_view(|_, cx| {
        let document = cx.new(|_| DocumentFixture);
        Shell::new(document.into(), HashMap::new(), registry, cx)
    })
}

fn draw(visual: &mut gpui::VisualTestContext) {
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
}

/// ヘッダー右クリック → メニューの「レイアウトのカスタマイズ」でカスタマイズ画面を開く。
fn open_customizer(shell: &gpui::Entity<Shell>, visual: &mut gpui::VisualTestContext) {
    draw(visual);
    let header = visual
        .debug_bounds("app-header")
        .expect("header is rendered");
    visual.simulate_mouse_down(header.center(), MouseButton::Right, gpui::Modifiers::none());
    visual.simulate_mouse_up(header.center(), MouseButton::Right, gpui::Modifiers::none());
    draw(visual);
    assert!(
        shell.read_with(visual, |shell, _| shell.chrome_menu.is_some()),
        "right click on a bar opens the context menu"
    );
    let item = visual
        .debug_bounds("chrome-menu-customize")
        .expect("customize item is in the menu");
    visual.simulate_click(item.center(), gpui::Modifiers::none());
    draw(visual);
    assert!(
        shell.read_with(visual, |shell, _| shell.editing_chrome()),
        "the menu item opens the customization tab in Main"
    );
    assert!(visual.debug_bounds("chrome-customizer").is_some());
    assert!(visual.debug_bounds("chrome-palette").is_some());
}

#[gpui::test]
fn right_click_on_the_header_opens_the_customizer(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(600.0)));
    open_customizer(&shell, visual);
}

#[gpui::test]
fn escape_keeps_the_customize_tab_like_other_main_tabs(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(600.0)));
    open_customizer(&shell, visual);
    visual.simulate_keystrokes("escape");
    draw(visual);
    assert!(
        shell.read_with(visual, |shell, _| shell.editing_chrome()),
        "設定と同じ Main のタブなので Escape では閉じない"
    );
}

#[gpui::test]
fn pressing_a_bar_item_keeps_the_customize_tab(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(600.0)));
    open_customizer(&shell, visual);
    let search = visual
        .debug_bounds("header-search")
        .expect("top bar search is rendered");
    visual.simulate_mouse_down(search.center(), MouseButton::Left, gpui::Modifiers::none());
    draw(visual);
    assert!(
        shell.read_with(visual, |shell, _| shell.editing_chrome()),
        "バー側の操作でカスタマイズのタブが閉じてはいけない"
    );
    visual.simulate_mouse_up(search.center(), MouseButton::Left, gpui::Modifiers::none());
}

#[gpui::test]
fn right_click_on_the_sidebar_rail_opens_the_menu_not_the_customizer(
    cx: &mut gpui::TestAppContext,
) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            for view in ["a", "b"] {
                let _ = shell
                    .shell
                    .layout
                    .open_tab(ZonePosition::Left, PanelTab::tool(view));
            }
            shell
                .shell
                .chrome
                .set_left_rail(protocol_types::extension_ui::SidebarColumns::One);
            cx.notify();
        });
    });
    draw(visual);
    let rail = visual
        .debug_bounds("sidebar-rail-Left")
        .expect("left sidebar rail");
    // セルの無い下端（レールの余白）を右クリックする。
    let blank = point(rail.center().x, rail.origin.y + rail.size.height - px(4.0));
    visual.simulate_mouse_down(blank, MouseButton::Right, gpui::Modifiers::none());
    visual.simulate_mouse_up(blank, MouseButton::Right, gpui::Modifiers::none());
    draw(visual);
    assert!(
        shell.read_with(visual, |shell, _| shell.chrome_menu.is_some()),
        "レールの余白の右クリックも面の操作メニューを出す"
    );
    assert!(
        !shell.read_with(visual, |shell, _| shell.editing_chrome()),
        "メニューを出すだけでカスタマイズは開かない"
    );
}

#[gpui::test]
fn custom_shortcut_picker_adds_an_item(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    // ページ全体が縦に伸びるので、ボタンまで見える高さで確かめる。
    visual.simulate_resize(gpui::size(px(900.0), px(900.0)));
    open_customizer(&shell, visual);
    let add = visual
        .debug_bounds("chrome-add-custom-shortcut")
        .expect("add shortcut button");
    visual.simulate_click(add.center(), gpui::Modifiers::none());
    draw(visual);
    assert!(shell.read_with(visual, |shell, _| shell.custom_shortcut_picker.is_some()));
    let candidate = visual
        .debug_bounds("chrome-shortcut-candidate-0")
        .expect("first candidate");
    visual.simulate_click(candidate.center(), gpui::Modifiers::none());
    draw(visual);
    assert_eq!(
        shell.read_with(visual, |shell, _| shell
            .shell
            .chrome
            .custom_shortcuts()
            .len()),
        1
    );
    assert!(shell.read_with(visual, |shell, _| shell.custom_shortcut_picker.is_none()));
}

#[gpui::test]
fn sidebar_rail_sits_outside_the_panel_and_follows_the_column_count(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            for view in ["a", "b", "c"] {
                let _ = shell
                    .shell
                    .layout
                    .open_tab(ZonePosition::Left, PanelTab::tool(view));
            }
            cx.notify();
        });
    });
    draw(visual);
    assert!(
        visual.debug_bounds("sidebar-rail-Left").is_none(),
        "レールなしでは外側の列を出さない"
    );

    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell
                .shell
                .chrome
                .set_left_rail(protocol_types::extension_ui::SidebarColumns::Two);
            cx.notify();
        });
    });
    draw(visual);
    let rail = visual
        .debug_bounds("sidebar-rail-Left")
        .expect("left sidebar rail");
    // ヘッダーのアイコンボタンと同じ 28px の正方形セル 2 列 + 列間 2px + パネルとの内側余白 8px。
    let cell = f32::from(tokens::size::HEADER_BUTTON);
    let inner = f32::from(tokens::spacing::GAP);
    assert_eq!(f32::from(rail.size.width), cell * 2.0 + 2.0 + inner);
    let panel = visual
        .debug_bounds("panel-header-left")
        .expect("left panel header");
    assert!(
        f32::from(rail.origin.x) + f32::from(rail.size.width) <= f32::from(panel.origin.x),
        "レールはパネルの外側に置く"
    );
}

/// 空の面でもレールだけ出す。「＋」でツールを開くとパネルができる。
#[gpui::test]
fn empty_zone_shows_a_rail_with_only_the_add_button(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.request_zone_open(ZonePosition::Right, true, cx);
            shell
                .shell
                .chrome
                .set_right_rail(protocol_types::extension_ui::SidebarColumns::One);
            cx.notify();
        });
    });
    draw(visual);
    assert!(
        visual.debug_bounds("sidebar-rail-empty-Right").is_some(),
        "タブの無い右にも空レールが出る"
    );
    assert!(
        visual.debug_bounds("sidebar-rail-Right").is_none(),
        "パネルが無いので通常レールは出ない"
    );
}

/// レールをオンにすると面も開く。閉じた面では何も起きないように見えるため。
#[gpui::test]
fn enabling_a_rail_opens_its_zone(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.request_zone_open(ZonePosition::Right, false, cx);
        });
    });
    assert!(!shell.read_with(visual, |shell, _| {
        shell.shell.layout.zone_open(ZonePosition::Right)
    }));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            use crate::main::chrome_settings::ChromeSettingChange;
            use protocol_types::extension_ui::SidebarColumns;
            shell.apply_chrome_setting(ChromeSettingChange::RightRail(SidebarColumns::One), cx);
        });
    });
    assert!(
        shell.read_with(visual, |shell, _| shell
            .shell
            .layout
            .zone_open(ZonePosition::Right)),
        "レールをオンにすると右ゾーンが開く"
    );
}

/// 左右のレールは同じ幅・同じ縦位置で、それぞれ外側の辺に付く。
#[gpui::test]
fn left_and_right_rails_are_mirror_symmetric(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(1000.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            for (position, view) in [
                (ZonePosition::Left, "left-panel"),
                (ZonePosition::Right, "right-panel"),
            ] {
                let _ = shell.shell.layout.open_tab(position, PanelTab::tool(view));
                shell.request_zone_open(position, true, cx);
                shell.shell.layout.finish_zone_transition(position);
            }
            shell
                .shell
                .chrome
                .set_left_rail(protocol_types::extension_ui::SidebarColumns::One);
            shell
                .shell
                .chrome
                .set_right_rail(protocol_types::extension_ui::SidebarColumns::One);
            cx.notify();
        });
    });
    draw(visual);
    let left = visual.debug_bounds("sidebar-rail-Left").expect("left rail");
    let right = visual
        .debug_bounds("sidebar-rail-Right")
        .expect("right rail");
    assert_eq!(left.size.width, right.size.width, "左右で同じ幅");
    assert_eq!(left.origin.y, right.origin.y, "左右で同じ縦位置");
    let left_header = visual
        .debug_bounds("panel-header-left")
        .expect("left header");
    let right_header = visual
        .debug_bounds("panel-header-right")
        .expect("right header");
    assert!(
        left.origin.x + left.size.width <= left_header.origin.x,
        "左レールは左パネルの外側"
    );
    assert!(
        right.origin.x + right.size.width >= right_header.origin.x + right_header.size.width,
        "右レールは右パネルの外側"
    );
}

/// 空の面の案内はレールを覆わない。右が空でもレールが見えて押せる。
#[gpui::test]
fn empty_zone_hint_does_not_cover_the_rail(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.request_zone_open(ZonePosition::Right, true, cx);
            shell
                .shell
                .layout
                .finish_zone_transition(ZonePosition::Right);
            shell
                .shell
                .chrome
                .set_right_rail(protocol_types::extension_ui::SidebarColumns::One);
            cx.notify();
        });
    });
    draw(visual);
    let zone = shell.read_with(visual, |shell, _| {
        shell
            .zone_bounds
            .borrow()
            .get(&ZonePosition::Right)
            .copied()
    });
    let rail = visual
        .debug_bounds("sidebar-rail-empty-Right")
        .expect("right empty rail");
    let hint = visual
        .debug_bounds("empty-zone-Right")
        .expect("right empty hint");
    assert!(
        hint.origin.x + hint.size.width <= rail.origin.x,
        "空の案内はレールの内側で止まる: hint={:?} rail={:?} zone={:?}",
        hint,
        rail,
        zone
    );
}

/// 右のレールは左と独立に出る。右パネルを開いて右だけ 1 列にする。
#[gpui::test]
fn right_rail_renders_independently_of_the_left(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(700.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            let _ = shell
                .shell
                .layout
                .open_tab(ZonePosition::Right, PanelTab::tool("a"));
            shell
                .shell
                .layout
                .finish_zone_transition(ZonePosition::Right);
            shell
                .shell
                .chrome
                .set_right_rail(protocol_types::extension_ui::SidebarColumns::One);
            cx.notify();
        });
    });
    draw(visual);
    assert!(
        visual.debug_bounds("sidebar-rail-Left").is_none(),
        "左を設定しなければ左のレールは出ない"
    );
    let rail = visual
        .debug_bounds("sidebar-rail-Right")
        .expect("right sidebar rail");
    // 1 列はセル 28px + パネルとの内側余白 8px。
    let cell = f32::from(tokens::size::HEADER_BUTTON);
    let inner = f32::from(tokens::spacing::GAP);
    assert_eq!(f32::from(rail.size.width), cell + inner);
}

#[gpui::test]
fn extension_view_custom_shortcut_keeps_the_resolved_label(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.update(|_, cx| {
        shell.update(cx, |shell, _| {
            let id = shell
                .shell
                .chrome
                .add_custom_shortcut(
                    "extensions.example.view-title".into(),
                    Some("Extension View".into()),
                    "extensions.example.open".into(),
                    "panel".into(),
                    ChromeSurface::TopBar,
                )
                .expect("custom shortcut");
            let slot = shell
                .shell
                .chrome
                .slots(ChromeSurface::TopBar, ChromeRegion::End)
                .into_iter()
                .find(|slot| slot.id == id)
                .expect("placed slot");
            assert_eq!(shell.chrome_slot_label(&slot), "Extension View");
        });
    });
}

#[gpui::test]
fn picker_candidate_for_an_extension_view_keeps_the_resolved_label(cx: &mut gpui::TestAppContext) {
    let mut registry = crate::test_support::registry();
    let descriptor = protocol_types::extension_ui::FeatureDescriptor::core("dev.example.extension")
        .contributes(protocol_types::extension_ui::UiContribution::view(
            "dev.example.view",
            protocol_types::extension_ui::UiSlot::ToolDock,
            "dev.example.view-title",
            "panel",
            0,
        ));
    registry.register(descriptor).unwrap();
    assert!(
        registry.set_view_open_command("dev.example.view".into(), Some("dev.example.open".into()))
    );
    let (shell, visual) = fixture_with_registry(registry, cx);
    visual.update(|_, cx| {
        let view = cx.new(|_| DocumentFixture);
        shell.update(cx, |shell, cx| {
            shell
                .feature_registry
                .register_shared_view("dev.example.view".into(), view.into());
            cx.notify();
        });
        shell.update(cx, |shell, _| {
            let candidate = shell
                .shortcut_candidates()
                .into_iter()
                .find(|(_, _, _, command, _)| command.as_str() == "dev.example.open")
                .expect("extension view candidate");
            let (display, label, resolved, command, icon) = candidate;
            assert!(
                resolved.is_some(),
                "extension view keeps its resolved display label"
            );
            let id = shell
                .shell
                .chrome
                .add_custom_shortcut(label, resolved, command, icon, ChromeSurface::TopBar)
                .expect("custom shortcut");
            let slot = shell
                .shell
                .chrome
                .slots(ChromeSurface::TopBar, ChromeRegion::End)
                .into_iter()
                .find(|slot| slot.id == id)
                .expect("placed slot");
            assert_eq!(shell.chrome_slot_label(&slot), display);
        });
    });
}

/// パレットの候補をバーへドラッグすると復帰する。「＋」ボタンは置かない。
#[gpui::test]
fn dragging_a_palette_item_to_a_bar_restores_it(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(900.0)));
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.shell.chrome.set_slot_hidden("chrome.status", true));
            cx.notify();
        });
    });
    open_customizer(&shell, visual);
    assert!(
        visual
            .debug_bounds("chrome-palette-chrome.status")
            .is_some(),
        "隠した項目は候補ギャラリーに出る"
    );
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.drop_chrome_item(
                &DraggedChromeItem {
                    id: "chrome.status".into(),
                    icon: crate::main::IconName::Plug,
                },
                ChromeSurface::TopBar,
                ChromeRegion::End,
                None,
                cx,
            );
        });
    });
    draw(visual);
    visual.update(|_, cx| {
        shell.update(cx, |shell, _| {
            assert!(
                shell
                    .shell
                    .chrome
                    .hidden_slots()
                    .iter()
                    .all(|slot| slot.id != "chrome.status"),
                "復帰した項目は候補に出ない"
            );
            assert!(
                shell
                    .shell
                    .chrome
                    .slots(ChromeSurface::TopBar, ChromeRegion::End)
                    .iter()
                    .any(|slot| slot.id == "chrome.status" && !slot.hidden),
                "バーへ落とすと表示に戻る"
            );
        });
    });
}

#[gpui::test]
fn dropping_an_item_onto_itself_keeps_the_layout(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            let before = shell.shell.chrome.all_slots();
            shell.drop_chrome_item(
                &DraggedChromeItem {
                    id: "chrome.status".into(),
                    icon: crate::main::IconName::Plug,
                },
                ChromeSurface::BottomBar,
                ChromeRegion::Center,
                Some("chrome.status"),
                cx,
            );
            assert_eq!(shell.shell.chrome.all_slots(), before);
        });
    });
}

/// 面の操作メニューはカスタマイズの入口だけを持つ。表示のオンオフは設定の
/// 「レイアウト」ページへ置くため、切り替え項目は出さない。
#[gpui::test]
fn bar_context_menu_holds_only_the_customizer_entry(cx: &mut gpui::TestAppContext) {
    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(600.0)));
    draw(visual);
    let header = visual
        .debug_bounds("app-header")
        .expect("header is rendered");
    visual.simulate_mouse_down(header.center(), MouseButton::Right, gpui::Modifiers::none());
    visual.simulate_mouse_up(header.center(), MouseButton::Right, gpui::Modifiers::none());
    draw(visual);
    assert!(shell.read_with(visual, |shell, _| shell.chrome_menu.is_some()));
    assert!(visual.debug_bounds("chrome-menu-customize").is_some());
    assert!(visual.debug_bounds("chrome-menu-tab-display").is_none());
    assert!(visual.debug_bounds("chrome-menu-sidebar-columns").is_none());
    assert!(
        !shell.read_with(visual, |shell, _| shell.editing_chrome()),
        "メニューを出すだけでカスタマイズは開かない"
    );
}

/// 設定の「レイアウト」ページが読み書きする表示状態。適用は chrome へ即時反映する。
/// 左右のレールは連動しない。
#[gpui::test]
fn chrome_settings_view_and_apply_change_chrome(cx: &mut gpui::TestAppContext) {
    use crate::main::chrome_settings::{ChromeSettingChange, ChromeSettingsView};
    use protocol_types::extension_ui::SidebarColumns;

    let (shell, visual) = fixture(cx);
    visual.simulate_resize(gpui::size(px(900.0), px(600.0)));
    draw(visual);
    let before: ChromeSettingsView =
        shell.read_with(visual, |shell, _| shell.chrome_settings_view());
    assert!(before.bottom_bar);
    assert_eq!(before.left_rail, SidebarColumns::None);
    assert_eq!(before.right_rail, SidebarColumns::None);

    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.apply_chrome_setting(ChromeSettingChange::BottomBar(false), cx);
            shell.apply_chrome_setting(ChromeSettingChange::LeftRail(SidebarColumns::Two), cx);
            shell.apply_chrome_setting(ChromeSettingChange::RightRail(SidebarColumns::One), cx);
        });
    });
    let after: ChromeSettingsView =
        shell.read_with(visual, |shell, _| shell.chrome_settings_view());
    assert!(!after.bottom_bar);
    assert_eq!(after.left_rail, SidebarColumns::Two);
    assert_eq!(after.right_rail, SidebarColumns::One);

    // 変わらない値の適用は何もしない。
    visual.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.apply_chrome_setting(ChromeSettingChange::LeftRail(SidebarColumns::Two), cx);
        });
    });
    let unchanged: ChromeSettingsView =
        shell.read_with(visual, |shell, _| shell.chrome_settings_view());
    assert_eq!(unchanged, after);
}
