use super::*;

#[gpui::test]
fn status_bar_reports_context_branch_head_and_conflicts(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| sf_ui_kit::theme::init(&ThemeId::new("snowfairy.dark"), None, cx));
    let (_, visual) = cx.add_window_view(|_, cx| feature(cx));
    visual.simulate_resize(gpui::size(px(1000.), px(1100.)));
    draw(visual);
    let bar = visual.debug_bounds("git-status-bar").unwrap();
    assert!(bar.size.height > px(0.0));
}

#[gpui::test]
fn a_long_work_target_path_does_not_force_horizontal_overflow(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| sf_ui_kit::theme::init(&ThemeId::new("snowfairy.dark"), None, cx));
    let (feature, visual) = cx.add_window_view(|_, cx| {
        let mut feature = feature(cx);
        // context_label は root.rs が実パスから作る。長いパスでも横スクロールを強制しない。
        feature.context_label = format!("Desktop · C:/{}", "very-long-directory/".repeat(20));
        feature
    });
    visual.simulate_resize(gpui::size(px(360.), px(900.)));
    draw(visual);
    let bar = visual.debug_bounds("git-status-bar").unwrap();
    assert!(
        bar.right() <= px(360.),
        "長い作業対象パスがPanel幅を超えている: {bar:?}"
    );
    assert!(
        feature.read_with(visual, |feature, _| !feature.context_label.is_empty()),
        "ラベル自体は保持する（省略表示だけ）"
    );
}

#[gpui::test]
fn view_relies_on_the_shared_panel_padding_without_adding_its_own(cx: &mut gpui::TestAppContext) {
    // panel_frame と同じく panel_content の内側へ Git view を描画する。
    struct PanelBody(gpui::Entity<GitFeature>);

    impl Render for PanelBody {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            sf_ui_kit::components::panel_content(div().w_full().child(self.0.clone()))
        }
    }

    cx.update(|cx| sf_ui_kit::theme::init(&ThemeId::new("snowfairy.dark"), None, cx));
    let (_, visual) = cx.add_window_view(|_, cx| PanelBody(cx.new(feature)));
    visual.simulate_resize(gpui::size(px(1000.), px(1100.)));
    draw(visual);
    let padding = f32::from(tokens::spacing::PANEL_CONTENT_X);
    let bar = visual.debug_bounds("git-status-bar").unwrap();
    assert_eq!(f32::from(bar.origin.x), padding, "左の余白は共通定義だけ");
    // 右端は隣のPaneで決まるため、行の終端で確認する。
    let diff = visual.debug_bounds("git-diff-pane").unwrap();
    assert_eq!(
        f32::from(diff.right()),
        f32::from(px(1000.)) - padding,
        "Feature側で左右の余白を二重に足していない"
    );
}

#[gpui::test]
fn commit_stays_the_first_operation_before_the_other_groups(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| sf_ui_kit::theme::init(&ThemeId::new("snowfairy.dark"), None, cx));
    let (_, visual) = cx.add_window_view(|_, cx| feature(cx));
    visual.simulate_resize(gpui::size(px(1000.), px(700.)));
    draw(visual);
    let commit = visual.debug_bounds("git-commit").unwrap();
    let fetch = visual.debug_bounds("git-action-fetch").unwrap();
    let create = visual.debug_bounds("git-worktree-create").unwrap();
    assert!(commit.top() < fetch.top());
    assert!(fetch.top() < create.top());
}

#[gpui::test]
fn files_and_diff_panes_sit_side_by_side_when_wide_and_stack_when_narrow(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(|cx| sf_ui_kit::theme::init(&ThemeId::new("snowfairy.dark"), None, cx));
    let (_, visual) = cx.add_window_view(|_, cx| feature(cx));
    visual.simulate_resize(gpui::size(px(1100.), px(700.)));
    draw(visual);
    let files = visual.debug_bounds("git-files-pane").unwrap();
    let diff = visual.debug_bounds("git-diff-pane").unwrap();
    assert_eq!(diff.top(), files.top());
    assert!(diff.left() > files.right());

    visual.simulate_resize(gpui::size(px(420.), px(700.)));
    draw(visual);
    let files = visual.debug_bounds("git-files-pane").unwrap();
    let diff = visual.debug_bounds("git-diff-pane").unwrap();
    assert!(diff.top() >= files.bottom());
    assert_eq!(diff.left(), files.left());
}
