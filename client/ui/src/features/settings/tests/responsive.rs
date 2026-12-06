use super::*;

/// 狭いペインではナビを畳み、左上のトグルと少ない余白で組み直す。
///
/// 幅は描いた後でしか分からないため、1フレーム目は広い側で組まれる。
/// 測った幅で組み直した2フレーム目を見る。
#[cfg(debug_assertions)]
#[gpui::test]
fn a_narrow_pane_collapses_the_nav_and_keeps_the_fields_inside(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        theme::init(&ThemeId::new("snowfairy.dark"), None, cx);
        let settings = client_state::SettingsSession::load(Arc::new(MemorySettings)).unwrap();
        SettingsCoordinator::init(settings, cx);
    });
    let (feature, visual) = cx.add_window_view(|_, cx| SettingsFeature::new(cx));
    let pane = px(420.0);
    let draw = |visual: &mut gpui::VisualTestContext| {
        visual.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear();
        });
    };
    visual.simulate_resize(gpui::size(pane, px(700.0)));
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.select_page("appearance.theme", cx);
        });
    });
    for _ in 0..2 {
        draw(&mut *visual);
    }
    let toggle = visual
        .debug_bounds("settings-nav-toggle")
        .expect("狭いペインではナビを開くトグルを出す");
    let search = visual.debug_bounds("settings-search").expect("検索欄");
    assert!(search.right() <= pane, "検索欄をペインの幅に収める");
    let trigger = visual
        .debug_bounds("settings-choice-ui.theme")
        .expect("選択枠");
    assert!(trigger.right() <= pane, "選択枠をペインの幅に収める");

    // 開いたナビは細い列にせず、内容と入れ替えてペインの幅を使う。
    visual.simulate_click(toggle.center(), gpui::Modifiers::none());
    draw(&mut *visual);
    let nav = visual.debug_bounds("main-settings-nav").expect("ナビ");
    assert_eq!(
        nav.size.width, search.size.width,
        "ナビは検索欄と同じ幅まで広がる"
    );
    assert!(nav.right() <= pane, "ナビをペインの幅に収める");

    // ページを選んだら閉じて内容に戻る。
    visual.update(|_, cx| {
        feature.update(cx, |feature, cx| {
            feature.select_page("appearance.syntax", cx);
        });
    });
    assert!(!feature.read_with(visual, |feature, _| feature.nav_open));
}
