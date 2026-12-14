use super::*;
use sf_protocol::settings::PageAvailability;

fn view_session(
    content_type: &str,
    active: bool,
) -> (
    sf_app_core::client_state::ExtensionContributionSession,
    sf_app_core::client_state::ExtensionContributionSnapshot,
) {
    let settings =
        sf_app_core::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
    let session = settings.extension_contributions();
    let generation = session.begin_reload();
    session
        .apply(
            generation,
            serde_json::from_value(serde_json::json!({
                "extensions": [{
                    "id": "dev.example.extension",
                    "version": "1.0.0",
                    "installed": true,
                    "enabled": true,
                    "active": active,
                }],
                "contributions": [{
                    "extension_id": "dev.example.extension",
                    "declaration": {
                        "schema": 1,
                        "translations": [{
                            "target": "dev.example.extension",
                            "locale": "en-US",
                            "messages": {"terminal.title": "Terminal"},
                        }],
                    },
                    "views": {
                        "schema": 1,
                        "views": [{
                            "id": "dev.example.extension.view",
                            "content_type": content_type,
                            "title": "terminal.title",
                            "default_zone": "bottom",
                        }],
                    },
                }],
            }))
            .unwrap(),
        )
        .unwrap();
    let snapshot = session.snapshot().expect("snapshot がある");
    (session, snapshot)
}

/// Terminal の設定ページは本体機能のページとして常に表示し、描画まで到達する（#720）。
#[gpui::test]
fn terminal_pages_are_always_visible_and_render(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        SettingsCoordinator::init(
            sf_app_core::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap(),
            cx,
        );
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    visual.simulate_resize(gpui::size(px(1000.0), px(800.0)));
    visual.update(|_, cx| {
        let pages = feature.read(cx).visible_pages();
        assert!(pages.contains(&"terminal.font"), "{pages:?}");
        assert!(pages.contains(&"terminal.startup"), "{pages:?}");
    });
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| feature.select_page("terminal.font", cx));
    });
    visual.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear();
    });
    assert!(visual.debug_bounds("settings-content").is_some());
    assert!(
        visual
            .debug_bounds("settings-choice-terminal.caret-shape")
            .is_some(),
        "Terminal の設定行が描画されていない"
    );
}

/// 宣言された供給元はすべて評価器の網羅 match で解決できる。
#[gpui::test]
fn every_page_provider_resolves_through_the_evaluator(cx: &mut gpui::TestAppContext) {
    let feature = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        SettingsCoordinator::init(
            sf_app_core::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap(),
            cx,
        );
        cx.new(SettingsFeature::new)
    });
    let catalog = sf_protocol::settings::catalog();
    cx.update(|cx| {
        for provider in sf_protocol::settings::PageProvider::ALL {
            let page = catalog
                .pages()
                .iter()
                .find(|page| {
                    page.availability
                        == PageAvailability::Provided {
                            provider: *provider,
                        }
                })
                .unwrap_or_else(|| panic!("供給元 {provider:?} を参照するページがありません"));
            let _ = feature.read(cx).page_available(page);
        }
    });
}

/// host.web の検索語は title・操作ラベル・説明文を同じ haystack で照合する。
#[gpui::test]
fn host_web_search_spans_title_and_actions(cx: &mut gpui::TestAppContext) {
    let control: Arc<dyn WebAccessControl> = Arc::new(TestWeb::default());
    let feature = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        SettingsCoordinator::init(
            sf_app_core::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap(),
            cx,
        );
        cx.new(|cx| SettingsFeature::with_web_access(cx, Some(control)))
    });
    // #612 の改名で title から「Web access」が消えたため、新しい表記に追随する。
    // 2語の AND 照合（title と説明文にまたがる語）は変えない。
    for query in ["web connection", "devices"] {
        feature.update(cx, |feature, _| feature.query = query.to_owned());
        cx.update(|cx| {
            assert!(
                feature.read(cx).visible_pages().contains(&"host.web"),
                "検索語 {query} で host.web が残る"
            );
        });
    }
}

/// 分類を持たないページは host.web、extensions.settings の順でナビ末尾に並ぶ。
#[gpui::test]
fn appended_pages_keep_the_declared_order(cx: &mut gpui::TestAppContext) {
    let control: Arc<dyn WebAccessControl> = Arc::new(TestWeb::default());
    let feature = cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        SettingsCoordinator::init(
            sf_app_core::client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap(),
            cx,
        );
        let feature = cx.new(|cx| SettingsFeature::with_web_access(cx, Some(control)));
        let (session, _) = view_session("example.grid.v1", true);
        feature.update(cx, |feature, cx| {
            feature.set_extension_contributions(Some(session), cx)
        });
        feature
    });
    cx.update(|cx| {
        let pages = feature.read(cx).visible_pages();
        assert_eq!(
            &pages[pages.len().saturating_sub(2)..],
            &["host.web", "extensions.settings"]
        );
    });
}
