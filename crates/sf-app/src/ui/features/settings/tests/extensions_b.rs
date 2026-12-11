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
        let settings = sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
            let settings = sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
    let deadline = crate::ui::time::Instant::now() + std::time::Duration::from_secs(3);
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
            crate::ui::time::Instant::now() < deadline,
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
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
        cx.new(SettingsFeature::new)
    });
    cx.update(|cx| {
        feature.update(cx, |feature, _| {
            assert!(feature.visible_pages().contains(&"terminal.font"));
            feature.set_active_extension_views([(
                sf_protocol::settings::PAGE_FEATURE_TERMINAL.to_owned(),
                sf_protocol::settings::PAGE_VIEW_TERMINAL_GRID.to_owned(),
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
        let settings =
            sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
        let catalog = sf_protocol::settings::catalog();
        let size = catalog
            .settings_of("terminal.font")
            .find(|field| field.key == sf_protocol::settings::TERMINAL_FONT_SIZE)
            .unwrap();
        let family = catalog
            .settings_of("terminal.font")
            .find(|field| field.key == sf_protocol::settings::TERMINAL_FONT_FAMILY)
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

/// 拡張の真偽値は、候補の数ではなくチェックボックス1つで出す。
#[cfg(debug_assertions)]
#[gpui::test]
fn a_boolean_extension_setting_is_a_checkbox(cx: &mut gpui::TestAppContext) {
    let session = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = sf_workspace::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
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
