use super::*;
use gpui::ScrollHandle;
use sf_protocol::terminal::{TerminalCursor, TerminalId};
use sf_ui_kit::components::CellGridMetrics;

#[test]
fn visible_row_range_clamps_old_offsets_and_keeps_overscan() {
    for (total, visible, first, expected) in [
        (100, 20, 10, 10..32),
        (20, 10, 1_000, 10..20),
        (5, 20, 1_000, 0..5),
        (0, 20, 1_000, 0..0),
    ] {
        assert_eq!(visible_row_range(total, visible, first), expected);
    }
}

#[test]
fn caret_shape_changes_only_the_painted_rectangle() {
    let cursor = TerminalCursor {
        row: 2,
        column: 3,
        visible: true,
    };
    let origin = gpui::point(px(10.0), px(20.0));
    let cell_width = px(8.0);
    let row_height = px(20.0);

    let block = caret_bounds(
        origin,
        cursor,
        cell_width,
        row_height,
        sf_protocol::settings::TerminalCaretShape::Block,
    );
    let bar = caret_bounds(
        origin,
        cursor,
        cell_width,
        row_height,
        sf_protocol::settings::TerminalCaretShape::Bar,
    );
    let underline = caret_bounds(
        origin,
        cursor,
        cell_width,
        row_height,
        sf_protocol::settings::TerminalCaretShape::Underline,
    );

    assert_eq!(block.origin, gpui::point(px(34.0), px(60.0)));
    assert_eq!(block.size, gpui::size(cell_width, row_height));
    assert!(bar.size.width < cell_width);
    assert_eq!(bar.size.height, row_height);
    assert_eq!(underline.size.width, cell_width);
    assert!(underline.size.height < row_height);
    assert_eq!(
        underline.origin.y + underline.size.height,
        block.origin.y + row_height
    );
}

fn output(id: &str, revision: u64) -> Option<(TerminalId, u64)> {
    Some((TerminalId::new(id), revision))
}

#[test]
fn scroll_follow_reserves_retry_then_finishes_with_unchanged_output() {
    let mut state = None;
    let handle = ScrollHandle::new();
    let row_height = px(16.0);
    assert!(follow_output(
        &mut state,
        output("first", 1),
        true,
        Some(120),
        &handle,
        px(0.0),
        row_height
    ));
    assert_eq!(state, Some(None));
    assert!(!retry_after_layout(&state, px(0.0)));
    assert!(retry_after_layout(&state, px(320.0)));
    assert!(!follow_output(
        &mut state,
        output("first", 1),
        true,
        Some(120),
        &handle,
        px(320.0),
        row_height
    ));
    assert_eq!(handle.offset().y, px(320.0 - 121.0 * 16.0));
    assert_eq!(state, Some(output("first", 1)));
    assert!(!retry_after_layout(&state, px(320.0)));
}

#[test]
fn scroll_follow_with_layout_scrolls_immediately_and_only_once() {
    let mut state = None;
    let handle = ScrollHandle::new();
    let row_height = px(16.0);
    assert!(!follow_output(
        &mut state,
        output("first", 1),
        true,
        Some(120),
        &handle,
        px(320.0),
        row_height
    ));
    assert_eq!(state, Some(output("first", 1)));
    assert_eq!(handle.offset().y, px(-1616.0));
    handle.set_offset(gpui::point(px(0.0), px(0.0)));
    assert!(!follow_output(
        &mut state,
        output("first", 1),
        true,
        Some(120),
        &handle,
        px(320.0),
        row_height
    ));
    assert_eq!(handle.offset().y, px(0.0));
}

#[test]
fn scroll_follow_completes_pending_without_cursor_or_focus() {
    for (focused, cursor) in [(true, None), (false, Some(120))] {
        let mut state = Some(None);
        assert!(!follow_output(
            &mut state,
            output("first", 1),
            focused,
            cursor,
            &ScrollHandle::new(),
            px(0.0),
            px(16.0)
        ));
        assert_eq!(state, Some(output("first", 1)));
    }
}

#[test]
fn scroll_follow_retries_after_terminal_switch_and_new_snapshot_revision() {
    let handle = ScrollHandle::new();
    let row_height = px(16.0);
    let mut state = Some(output("first", 1));
    for next in [output("second", 1), output("first", 1), output("first", 2)] {
        assert!(follow_output(
            &mut state,
            next.clone(),
            true,
            Some(120),
            &handle,
            px(0.0),
            row_height
        ));
        assert!(retry_after_layout(&state, px(320.0)));
        assert!(!follow_output(
            &mut state,
            next.clone(),
            true,
            Some(120),
            &handle,
            px(320.0),
            row_height
        ));
        assert_eq!(state, Some(next));
    }
}

#[cfg(test)]
mod declaration_tests;

mod selection_tests;
mod support;

/// 全体フィットは画面全体が収まり、拡大すると横幅までに留まる。
#[test]
fn fit_scale_fits_the_whole_screen_and_stops_at_the_width() {
    let metrics = CellGridMetrics {
        cell_width: px(10.0),
        row_height: px(20.0),
        font_family: "Test".into(),
        font_size: px(13.0),
    };
    // 800x480 の画面を、横 800・縦 100 の表示領域で見る。
    let screen = sf_protocol::terminal::TerminalScreen::empty(
        sf_protocol::terminal::TerminalSize::new(80, 24),
    );
    let viewport = gpui::size(px(800.0), px(100.0));
    let fit = fit_scale(&metrics, viewport, &screen, 0);
    assert!(
        (fit - 100.0 / 480.0).abs() < 0.001,
        "全体が収まる倍率: {fit}"
    );
    // 拡大は横幅いっぱいまで。それ以上は横スクロールになるため止める。
    let widest = fit_scale(&metrics, viewport, &screen, MAX_ZOOM_STEP);
    assert!((widest - 1.0).abs() < 0.001, "横幅と同じ倍率: {widest}");
    let middle = fit_scale(&metrics, viewport, &screen, MAX_ZOOM_STEP / 2);
    assert!(
        fit < middle && middle < widest,
        "段階的に拡大する: {middle}"
    );
}
