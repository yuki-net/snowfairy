use super::*;

/// 見出しを閉じると、その子の行の高さが 0 になって下が詰まる。
#[cfg(debug_assertions)]
#[gpui::test]
fn closing_a_branch_hides_its_children(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let draw = |visual: &mut gpui::VisualTestContext| {
        visual.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear();
        });
    };
    // ナビが切れない高さにして、ナビ全体の高さで比べる。
    visual.simulate_resize(gpui::size(px(1200.0), px(2000.0)));
    draw(&mut *visual);
    draw(&mut *visual);
    let open = visual
        .debug_bounds("main-settings-nav")
        .expect("ナビ")
        .size
        .height;
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.collapsed.insert("general");
            feature.nav_motion.borrow_mut().remove("general");
            cx.notify();
        });
    });
    draw(&mut *visual);
    draw(&mut *visual);
    let closed = visual
        .debug_bounds("main-settings-nav")
        .expect("ナビ")
        .size
        .height;
    assert!(
        closed < open,
        "閉じた枝の子のぶんだけ低くなる: open={open:?} closed={closed:?}"
    );
}

#[cfg(debug_assertions)]
#[gpui::test]
fn navigation_scrolls_to_sections_without_moving_navigation(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let nav = visual
        .debug_bounds("main-settings-nav")
        .expect("navigation");
    let target = feature.read_with(visual, |feature, _| {
        *feature.visible_pages().last().unwrap()
    });
    visual.update(|_, cx| feature.update(cx, |feature, cx| feature.select_page(target, cx)));
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    feature.read_with(visual, |feature, _| {
        assert!(feature.content_scroll.handle().offset().y < px(0.0));
        assert_eq!(feature.page, target);
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    feature.read_with(visual, |feature, _| assert_eq!(feature.page, target));
    assert_eq!(visual.debug_bounds("main-settings-nav"), Some(nav));
    let position = feature.read_with(visual, |feature, _| {
        feature.content_scroll.handle().bounds().center()
    });
    visual.simulate_event(gpui::ScrollWheelEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(10000.0))),
        modifiers: gpui::Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    feature.read_with(visual, |feature, _| {
        assert_eq!(feature.page, feature.visible_pages()[0]);
    });
    // スクロールバーのドラッグは wheel event を発行しない。
    visual.update(|window, cx| {
        let handle = feature.read(cx).content_scroll.handle();
        let max = crate::ui::gpui_compat::max_offset(&handle).height;
        handle.set_offset(gpui::point(px(0.0), -max / 2.0));
        window.refresh();
        window.draw(cx).clear();
    });
    feature.read_with(visual, |feature, _| {
        let pages = feature.visible_pages();
        let index = feature
            .content_scroll
            .handle()
            .top_item()
            .min(pages.len() - 1);
        assert_eq!(feature.page, pages[index]);
    });
}

/// 親の行も子と同じように選べる。シェブロンは開閉だけで、選択には伝わらない。
#[cfg(debug_assertions)]
#[gpui::test]
fn a_parent_row_can_be_selected_and_its_chevron_only_toggles(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let draw = |visual: &mut gpui::VisualTestContext| {
        visual.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear();
        });
    };
    visual.simulate_resize(gpui::size(px(1200.0), px(900.0)));
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| feature.select_page("language.locale", cx))
    });
    draw(&mut *visual);
    draw(&mut *visual);

    let parent = visual
        .debug_bounds("settings-nav-branch-general")
        .expect("親の行");
    visual.simulate_click(parent.center(), gpui::Modifiers::none());
    draw(&mut *visual);
    feature.read_with(visual, |feature, _| {
        assert_eq!(feature.nav_selected, Some("general"), "親を選ぶ");
        assert_eq!(feature.page, "appearance.theme", "子の先頭のページを開く");
    });

    let chevron = visual
        .debug_bounds("settings-nav-branch-toggle-general")
        .expect("シェブロン");
    visual.simulate_click(chevron.center(), gpui::Modifiers::none());
    draw(&mut *visual);
    feature.read_with(visual, |feature, _| {
        assert!(
            feature.collapsed.contains("general"),
            "シェブロンは開閉する"
        );
        assert_eq!(feature.page, "appearance.theme", "開閉でページは動かさない");
        assert_eq!(
            feature.nav_selected,
            Some("general"),
            "開閉で選択は動かさない"
        );
    });

    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.select_page("appearance.syntax", cx)
        })
    });
    feature.read_with(visual, |feature, _| {
        assert_eq!(feature.nav_selected, None, "子を選んだら印は子へ移る");
    });
}

/// 狭いペインでシェブロンを押しても、開閉だけでナビは閉じない。
#[cfg(debug_assertions)]
#[gpui::test]
fn the_chevron_keeps_the_narrow_nav_open(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let draw = |visual: &mut gpui::VisualTestContext| {
        visual.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear();
        });
    };
    visual.simulate_resize(gpui::size(px(420.0), px(700.0)));
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.nav_open = true;
            cx.notify();
        })
    });
    draw(&mut *visual);
    draw(&mut *visual);
    let page = feature.read_with(visual, |feature, _| feature.page);
    let chevron = visual
        .debug_bounds("settings-nav-branch-toggle-general")
        .expect("開いたナビのシェブロン");
    visual.simulate_click(chevron.center(), gpui::Modifiers::none());
    draw(&mut *visual);
    feature.read_with(visual, |feature, _| {
        assert!(
            feature.collapsed.contains("general"),
            "シェブロンは開閉する"
        );
        assert!(feature.nav_open, "開閉でナビを閉じない");
        assert_eq!(feature.page, page, "開閉でページは動かさない");
        assert_eq!(feature.nav_selected, None, "開閉で選択は動かさない");
    });
}
