use super::*;

/// 実画面で、同梱拡張の行にはバッジだけが出て操作（トグル）が出ないことを確認する。
/// 削除ボタンはこの画面に存在せず、取り外しは Host 側が `BUNDLED_EXTENSION` で拒否する (#463)。
#[cfg(debug_assertions)]
#[gpui::test]
fn the_extensions_page_renders_a_badge_and_no_toggle_for_bundled_entries(
    cx: &mut gpui::TestAppContext,
) {
    let session = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        let session = settings.extension_contributions();
        let generation = session.begin_reload();
        session
            .apply(
                generation,
                serde_json::from_value(serde_json::json!({"extensions":[
                    {"id":"snowfairy.terminal","version":"0.2.0","installed":true,"enabled":true,"active":true,"bundled":true},
                    {"id":"dev.example.plain","version":"1.0.0","installed":true,"enabled":true}
                ], "contributions":[]}))
                .unwrap(),
            )
            .unwrap();
        SettingsCoordinator::init(settings, cx);
        session
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.set_extension_contributions(Some(session.clone()), cx);
            feature.set_extension_manager(Some(Arc::new(|_, _, _| Err("unused".into()))));
            feature.select_page("extensions.settings", cx);
        })
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    // 同梱拡張にはバッジが出て、有効化トグルは出ない。
    assert!(
        visual
            .debug_bounds("extension-bundled-snowfairy.terminal")
            .is_some(),
        "同梱拡張にはバッジを出す"
    );
    assert!(
        visual
            .debug_bounds("extension-toggle-snowfairy.terminal")
            .is_none(),
        "同梱拡張には操作を出さない"
    );
    // 同梱でない拡張にはこれまでどおりトグルが出る。
    assert!(
        visual
            .debug_bounds("extension-toggle-dev.example.plain")
            .is_some(),
        "同梱でない拡張にはトグルを出す"
    );
    session.disconnect();
}

#[gpui::test]
fn contributed_settings_are_searchable_and_saved(cx: &mut gpui::TestAppContext) {
    let (feature, session) = cx.update(|cx| {
            theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
            let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
            let session = settings.extension_contributions();
            let generation = session.begin_reload();
            session.apply(generation, serde_json::from_value(serde_json::json!({"extensions":[], "contributions":[{
                "extension_id":"dev.example.terminal",
                "declaration":{"schema":1,"settings":[{"definition":{"name":"size","value_kind":"integer","scopes":["user"],"default":12},"label":"terminal.size"}],"translations":[{"target":"dev.example.terminal","locale":"en-US","messages":{"terminal.size":"Terminal Size"}}]}
            }]})).unwrap()).unwrap();
            SettingsCoordinator::init(settings, cx);
            let feature = cx.new(SettingsFeature::new);
            feature.update(cx, |feature, cx| feature.set_extension_contributions(Some(session.clone()), cx));
            (feature, session)
        });
    cx.update(|cx| {
        feature.update(cx, |feature, cx| {
            feature.query = "terminal size".into();
            assert!(feature.visible_pages().contains(&"extensions.settings"));
            assert_eq!(feature.extension_rows()[0].1, "Terminal Size");
            feature.save_extension(
                "extensions/dev.example.terminal/size".into(),
                Some(SettingValue::integer(18)),
                cx,
            );
        });
    });
    let deadline = crate::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let value = session
            .resolved()
            .unwrap()
            .extension_setting("extensions/dev.example.terminal/size")
            .unwrap()
            .value()
            .cloned();
        if value == Some(SettingValue::integer(18)) {
            break;
        }
        assert!(
            crate::time::Instant::now() < deadline,
            "拡張設定が保存されません"
        );
        std::thread::yield_now();
    }
    session.disconnect();
    cx.update(|cx| {
        assert!(
            !feature
                .read(cx)
                .visible_pages()
                .contains(&"extensions.settings")
        )
    });
}

#[gpui::test]
fn extension_terminal_hides_legacy_settings_pages(cx: &mut gpui::TestAppContext) {
    let feature = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
        cx.new(SettingsFeature::new)
    });
    cx.update(|cx| {
        feature.update(cx, |feature, _| {
            assert!(feature.visible_pages().contains(&"terminal.font"));
            feature.set_active_extension_views([(
                protocol_types::settings::PAGE_FEATURE_TERMINAL.to_owned(),
                protocol_types::settings::PAGE_VIEW_TERMINAL_GRID.to_owned(),
            )]);
            assert!(!feature.visible_pages().contains(&"terminal.font"));
            assert!(!feature.visible_pages().contains(&"terminal.startup"));
            feature.set_active_extension_views(std::iter::empty());
            assert!(feature.visible_pages().contains(&"terminal.font"));
        });
    });
}

#[gpui::test]
fn search_filters_settings_and_restores_them_when_cleared(cx: &mut gpui::TestAppContext) {
    let feature = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
        cx.new(SettingsFeature::new)
    });
    cx.update(|cx| {
        let search = feature.read(cx).search.clone();
        search.update(cx, |search, cx| {
            search.set_text("terminal font size".into(), cx)
        });
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let feature = feature.read(cx);
        assert_eq!(feature.visible_pages(), vec!["terminal.font"]);
        let catalog = protocol_types::settings::catalog();
        let size = catalog
            .settings_of("terminal.font")
            .find(|field| field.key == protocol_types::settings::TERMINAL_FONT_SIZE)
            .unwrap();
        let family = catalog
            .settings_of("terminal.font")
            .find(|field| field.key == protocol_types::settings::TERMINAL_FONT_FAMILY)
            .unwrap();
        assert!(feature.field_matches_search(size));
        assert!(!feature.field_matches_search(family));
    });
    cx.update(|cx| {
        let search = feature.read(cx).search.clone();
        search.update(cx, |search, cx| {
            search.set_text("no-such-setting-xyz".into(), cx)
        });
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(feature.read(cx).visible_pages().is_empty()));
    cx.update(|cx| {
        let search = feature.read(cx).search.clone();
        search.update(cx, |search, cx| search.set_text(String::new(), cx));
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(feature.read(cx).visible_pages().len() > 1));
}

/// 数値の項目は行の中の入力欄で編集し、確定すると数値として保存する。
#[cfg(debug_assertions)]
#[gpui::test]
fn integer_field_commits_the_typed_number(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.update(|window, cx| {
        feature.update(cx, |feature, cx| {
            feature.begin_text_edit(protocol_types::settings::TERMINAL_FONT_SIZE, window, cx)
        });
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    // 入力欄に数値を入れて確定する。
    feature.update(cx, |feature, cx| {
        if let Some(edit) = feature.editing.as_mut() {
            edit.draft = "16".to_owned();
        }
        feature.commit_text_edit(cx);
    });
    wait_for_settings(cx);
    cx.update(|cx| {
        assert_eq!(
            feature
                .read(cx)
                .values
                .value(protocol_types::settings::TERMINAL_FONT_SIZE),
            Some(&SettingValue::integer(16))
        )
    });
}

/// 見出しを閉じると、その子の行の高さが 0 になって下が詰まる。
#[cfg(debug_assertions)]
#[gpui::test]
fn closing_a_branch_hides_its_children(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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

/// 拡張の真偽値は、候補の数ではなくチェックボックス1つで出す。
#[cfg(debug_assertions)]
#[gpui::test]
fn a_boolean_extension_setting_is_a_checkbox(cx: &mut gpui::TestAppContext) {
    let session = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        let session = settings.extension_contributions();
        let generation = session.begin_reload();
        session
            .apply(
                generation,
                serde_json::from_value(serde_json::json!({"extensions":[], "contributions":[{
                    "extension_id":"dev.example.ligatures",
                    "declaration":{"schema":1,"settings":[{"definition":{"name":"enabled","value_kind":"flag","scopes":["user"],"default":false},"label":"ligatures.enabled"}],"translations":[{"target":"dev.example.ligatures","locale":"en-US","messages":{"ligatures.enabled":"Enable ligatures"}}]}
                }]}))
                .unwrap(),
            )
            .unwrap();
        SettingsCoordinator::init(settings, cx);
        session
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.set_extension_contributions(Some(session.clone()), cx);
            feature.select_page("extensions.settings", cx);
        });
    });
    let draw = |visual: &mut gpui::VisualTestContext| {
        visual.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear();
        });
    };
    draw(&mut *visual);
    let checkbox = visual
        .debug_bounds("extension-toggle-extensions/dev.example.ligatures/enabled")
        .expect("真偽値はチェックボックスで出す");
    visual.simulate_click(checkbox.center(), gpui::Modifiers::none());
    draw(&mut *visual);
    let saved = cx.update(|cx| {
        feature
            .read(cx)
            .extension
            .as_ref()
            .and_then(|session| session.resolved())
            .and_then(|values| {
                values
                    .extension_setting("extensions/dev.example.ligatures/enabled")
                    .and_then(|value| value.value())
                    .cloned()
            })
    });
    assert_eq!(
        saved,
        Some(SettingValue::flag(true)),
        "押すと真偽値を保存する"
    );
}

/// 入力欄は編集中も同じ高さで、押した瞬間に潰れたり伸びたりしない。
#[cfg(debug_assertions)]
#[gpui::test]
fn editing_a_value_field_keeps_its_height(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.select_page("terminal.font", cx);
        });
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let before = visual
        .debug_bounds("settings-value-terminal.font-size")
        .expect("入力欄");
    visual.update(|window, cx| {
        feature.update(cx, |feature, cx| {
            feature.begin_text_edit(protocol_types::settings::TERMINAL_FONT_SIZE, window, cx)
        });
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let after = visual
        .debug_bounds("settings-value-terminal.font-size")
        .expect("入力欄");
    assert_eq!(
        after.size.height, before.size.height,
        "編集中も高さを変えない"
    );
}

/// 候補のパネルは選択枠の幅に合わせ、高さは中身の行数で決まる。
#[cfg(debug_assertions)]
#[gpui::test]
fn choice_panel_matches_the_trigger_width_and_fits_its_rows(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let options = visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            let definition = protocol_types::settings::catalog()
                .definition(protocol_types::settings::UPDATE_MODE)
                .expect("更新の確認の定義がある");
            feature.options(definition, cx)
        })
    });
    assert!(options.len() > 2, "3つ以上の候補でパネルを出す");
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.open_choice = Some(protocol_types::settings::UPDATE_MODE);
            cx.notify();
        });
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let trigger = visual
        .debug_bounds("settings-choice-update.mode")
        .expect("選択枠");
    let panel = visual
        .debug_bounds("settings-choice-panel")
        .expect("候補パネル");
    assert_eq!(panel.size.width, trigger.size.width, "幅は選択枠に合わせる");
    // 高さは行数なりに伸び、全行を収める。
    let first = visual.debug_bounds("update.mode-0").expect("先頭の候補");
    assert!(
        panel.size.height >= first.size.height * options.len() as f32,
        "高さは全ての候補を収める"
    );
    assert!(panel.top() <= first.top());
}

#[cfg(debug_assertions)]
#[gpui::test]
fn two_option_choice_switches_in_place_and_saves_a_value(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let expected = visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            let definition = protocol_types::settings::catalog()
                .settings_of("appearance.theme")
                .next()
                .unwrap();
            feature.options(definition, cx)[1].0.clone()
        })
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(visual.debug_bounds("settings-search").is_some());
    let choice = visual
        .debug_bounds("settings-choice-ui.theme")
        .expect("theme choice");
    visual.simulate_click(choice.center(), gpui::Modifiers::none());
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    let option = visual.debug_bounds("ui.theme-1").expect("second theme");
    visual.simulate_click(option.center(), gpui::Modifiers::none());
    feature.read_with(visual, |feature, _| assert!(feature.open_choice.is_none()));
    wait_for_settings(cx);
    cx.update(|cx| {
        assert_eq!(
            feature
                .read(cx)
                .values
                .value(protocol_types::settings::UI_THEME),
            Some(&expected)
        )
    });
}

#[cfg(debug_assertions)]
#[gpui::test]
fn navigation_scrolls_to_sections_without_moving_navigation(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
        let max = crate::gpui_compat::max_offset(&handle).height;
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
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
