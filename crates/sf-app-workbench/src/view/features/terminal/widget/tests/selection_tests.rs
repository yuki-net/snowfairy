use gpui::{Modifiers, TestAppContext};

use super::support::*;

#[gpui::test]
fn left_drag_selects_cells_and_copies_the_selected_text(cx: &mut TestAppContext) {
    let (feature, visual) = open_terminal(
        cx,
        &["hello world", "second row", "third row"],
        Default::default(),
    );
    draw(visual);
    let grid = visual
        .debug_bounds("terminal-output")
        .expect("ターミナルが描画されている");
    let metrics = metrics(&feature, visual);
    let origin = grid.origin;

    visual.simulate_mouse_down(
        cell_center(origin, &metrics, 0, 2),
        gpui::MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(
        cell_center(origin, &metrics, 1, 3),
        gpui::MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        cell_center(origin, &metrics, 1, 3),
        gpui::MouseButton::Left,
        Modifiers::none(),
    );
    visual.run_until_parked();

    feature.read_with(visual, |feature, _| {
        let selection = feature.selection.expect("ドラッグで選択される");
        assert_eq!(
            selection.anchor,
            crate::view::features::terminal::selection::TerminalCellPos { row: 0, column: 2 }
        );
        assert_eq!(
            selection.head,
            crate::view::features::terminal::selection::TerminalCellPos { row: 1, column: 3 }
        );
    });

    feature.update(visual, |feature, cx| feature.copy(cx));
    let copied = visual
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("llo world\nseco"));
}

#[gpui::test]
fn left_click_without_drag_clears_the_selection(cx: &mut TestAppContext) {
    let (feature, visual) = open_terminal(cx, &["hello world"], Default::default());
    draw(visual);
    let grid = visual
        .debug_bounds("terminal-output")
        .expect("ターミナルが描画されている");
    let metrics = metrics(&feature, visual);

    visual.simulate_click(cell_center(grid.origin, &metrics, 0, 1), Modifiers::none());
    visual.run_until_parked();
    feature.read_with(visual, |feature, _| {
        assert!(
            feature.selection.is_none(),
            "クリックだけでは選択を残さない"
        );
    });

    // 入力すると確定済みの文字列を編集し続けられるよう選択を解除する。
    feature.update(visual, |feature, cx| {
        feature.selection = Some(
            crate::view::features::terminal::selection::TerminalSelection {
                anchor: crate::view::features::terminal::selection::TerminalCellPos {
                    row: 0,
                    column: 0,
                },
                head: crate::view::features::terminal::selection::TerminalCellPos {
                    row: 0,
                    column: 2,
                },
            },
        );
        feature.send_text("x".into(), cx);
    });
    feature.read_with(visual, |feature, _| {
        assert!(feature.selection.is_none(), "新規入力で選択を解除する");
    });
}

#[gpui::test]
fn marked_text_is_drawn_on_the_cursor_cell_without_changing_the_layout(cx: &mut TestAppContext) {
    let (feature, visual) = open_terminal(
        cx,
        &["prompt> ", "output"],
        sf_protocol::terminal::TerminalCursor {
            row: 0,
            column: 8,
            visible: true,
        },
    );
    draw(visual);
    let before = visual
        .debug_bounds("terminal-output")
        .expect("ターミナルが描画されている");
    assert!(
        visual.debug_bounds("terminal-ime-overlay").is_none(),
        "変換中でないときは重ねて描かない"
    );

    feature.update(visual, |feature, cx| {
        feature.marked = "にほんご".into();
        cx.notify();
    });
    draw(visual);
    let after = visual
        .debug_bounds("terminal-output")
        .expect("ターミナルが描画されている");
    assert_eq!(before, after, "変換中も描画領域の大きさは変わらない");

    let metrics = metrics(&feature, visual);
    let overlay = visual
        .debug_bounds("terminal-ime-overlay")
        .expect("変換中の文字列がターミナル内に描かれる");
    // 配置は端数が丸められるため、セル幅で割った位置で比較する。
    let column = f32::from(overlay.origin.x - before.origin.x) / f32::from(metrics.cell_width);
    assert!(
        (column - 8.0).abs() < 0.05,
        "変換中の文字列はカーソルセルに重なる: {column}"
    );
    assert_eq!(overlay.origin.y, before.origin.y);
}

#[gpui::test]
fn ime_candidate_bounds_follow_the_cursor_cell(cx: &mut TestAppContext) {
    let (feature, visual) = open_terminal(
        cx,
        &["prompt> ", "output"],
        sf_protocol::terminal::TerminalCursor {
            row: 1,
            column: 3,
            visible: true,
        },
    );
    draw(visual);
    let grid = visual
        .debug_bounds("terminal-output")
        .expect("ターミナルが描画されている");
    let metrics = metrics(&feature, visual);

    let bounds = visual
        .update(|window, cx| {
            feature.update(cx, |feature, cx| {
                gpui::EntityInputHandler::bounds_for_range(feature, 0..0, grid, window, cx)
            })
        })
        .expect("カーソル位置を返す");

    assert_eq!(
        bounds.origin,
        gpui::point(
            grid.origin.x + gpui::px(3.0 * f32::from(metrics.cell_width)),
            grid.origin.y + gpui::px(f32::from(metrics.row_height)),
        ),
        "変換候補ウィンドウはカーソルセルを基準にする"
    );
    assert_eq!(
        bounds.size,
        gpui::size(metrics.cell_width, metrics.row_height)
    );
}
