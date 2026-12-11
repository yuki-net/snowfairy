use super::*;

/// 数値の項目は行の中の入力欄で編集し、確定すると数値として保存する。
#[cfg(debug_assertions)]
#[gpui::test]
fn integer_field_commits_the_typed_number(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.update(|window, cx| {
        feature.update(cx, |feature, cx| {
            feature.begin_text_edit(sf_protocol::settings::TERMINAL_FONT_SIZE, window, cx)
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
                .value(sf_protocol::settings::TERMINAL_FONT_SIZE),
            Some(&SettingValue::integer(16))
        )
    });
}

/// 入力欄は編集中も同じ高さで、押した瞬間に潰れたり伸びたりしない。
#[cfg(debug_assertions)]
#[gpui::test]
fn editing_a_value_field_keeps_its_height(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
            feature.begin_text_edit(sf_protocol::settings::TERMINAL_FONT_SIZE, window, cx)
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
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let options = visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            let definition = sf_protocol::settings::catalog()
                .definition(sf_protocol::settings::UPDATE_MODE)
                .expect("更新の確認の定義がある");
            feature.options(definition, cx)
        })
    });
    assert!(options.len() > 2, "3つ以上の候補でパネルを出す");
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.open_choice = Some(sf_protocol::settings::UPDATE_MODE);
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
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let expected = visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            let definition = sf_protocol::settings::catalog()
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
                .value(sf_protocol::settings::UI_THEME),
            Some(&expected)
        )
    });
}
