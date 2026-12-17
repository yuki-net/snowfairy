use gpui::{Pixels, Point, point};

use sf_protocol::terminal::{TerminalRow, TerminalScreen};

use crate::view::features::terminal::TerminalFeature;
use crate::view::features::terminal::TerminalMetrics;

/// 等幅グリッドのセル位置。行はスクロールバックを含む表示行の通し番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TerminalCellPos {
    pub(super) row: usize,
    pub(super) column: u16,
}

/// 左ドラッグで指定したセル範囲。`anchor` は押下セル、`head` は現在のセル。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TerminalSelection {
    pub(super) anchor: TerminalCellPos,
    pub(super) head: TerminalCellPos,
}

impl TerminalSelection {
    pub(super) fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// 開始側と終了側を行・列の小さい順に揃える。逆方向へドラッグしても同じ範囲にする。
    fn ordered(&self) -> (TerminalCellPos, TerminalCellPos) {
        if (self.anchor.row, self.anchor.column) <= (self.head.row, self.head.column) {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    /// 指定行で選択に含まれる列の範囲（両端を含む）。行が選択の外なら `None`。
    pub(super) fn columns_in_row(&self, row: usize, columns: u16) -> Option<(u16, u16)> {
        let (start, end) = self.ordered();
        if columns == 0 || row < start.row || row > end.row {
            return None;
        }
        let last = columns - 1;
        Some((
            if row == start.row {
                start.column.min(last)
            } else {
                0
            },
            if row == end.row {
                end.column.min(last)
            } else {
                last
            },
        ))
    }
}

/// 表示行の通し番号から行を引く。スクロールバックを先に数える。
pub(super) fn display_row(screen: &TerminalScreen, index: usize) -> Option<&TerminalRow> {
    let scrollback = screen.scrollback.len();
    if index < scrollback {
        screen.scrollback.get(index)
    } else {
        screen.rows.get(index - scrollback)
    }
}

/// ウィンドウ座標をセル位置へ変換する。`origin` は表示行 0 の 0 列目の左上。
pub(super) fn cell_at(
    position: Point<Pixels>,
    origin: Point<Pixels>,
    metrics: &TerminalMetrics,
    columns: u16,
    rows: usize,
) -> TerminalCellPos {
    let column = (f32::from(position.x - origin.x) / f32::from(metrics.cell_width))
        .floor()
        .max(0.0) as u16;
    let row = (f32::from(position.y - origin.y) / f32::from(metrics.row_height))
        .floor()
        .max(0.0) as usize;
    TerminalCellPos {
        row: row.min(rows.saturating_sub(1)),
        column: column.min(columns.saturating_sub(1)),
    }
}

/// 選択範囲の文字列。行末の空白を落とし、折り返した行は改行せずに連結する。
pub(super) fn selection_text(screen: &TerminalScreen, selection: &TerminalSelection) -> String {
    let (start, end) = selection.ordered();
    let mut text = String::new();
    let mut previous: Option<(usize, bool)> = None;
    for index in start.row..=end.row {
        let Some(row) = display_row(screen, index) else {
            continue;
        };
        let columns = row.cells.len() as u16;
        let Some((first, last)) = selection.columns_in_row(index, columns) else {
            continue;
        };
        // 折り返し行の続きは同じ論理行なので改行しない。
        if let Some((previous_row, wrapped)) = previous
            && !(wrapped && previous_row + 1 == index)
        {
            text.push('\n');
        }
        let mut line = String::new();
        let mut column = 0u16;
        for cell in &row.cells {
            let cell_column = column;
            column = column.saturating_add(u16::from(cell.width));
            // ワイド文字の spacer (width 0) は前のセルが文字を持つ。
            if cell.width == 0 || cell_column < first || cell_column > last {
                continue;
            }
            line.push_str(&cell.text);
        }
        text.push_str(line.trim_end());
        previous = Some((index, row.wrapped));
    }
    text
}

impl TerminalFeature {
    /// マウス位置に対応するセル。直近の描画に使った寸法と表示領域から求める。
    fn cell_at_position(&self, position: Point<Pixels>) -> Option<TerminalCellPos> {
        let metrics = self.display_metrics()?;
        let screen = self.active_screen()?;
        let handle = self.scroll.handle();
        let bounds = handle.bounds();
        let offset = handle.offset();
        let origin = point(bounds.left() + offset.x, bounds.top() + offset.y);
        Some(cell_at(
            position,
            origin,
            &metrics,
            screen.size.columns,
            self.display_row_count(),
        ))
    }

    /// 押下セルを選択の開始位置にする。ドラッグが無ければ離した時点で解除する。
    pub(super) fn begin_selection(
        &mut self,
        position: Point<Pixels>,
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(cell) = self.cell_at_position(position) else {
            return;
        };
        self.selection = Some(TerminalSelection {
            anchor: cell,
            head: cell,
        });
        self.selecting = true;
        cx.notify();
    }

    /// 左ボタンを押したままの移動で選択の終端を伸ばす。
    pub(super) fn extend_selection(
        &mut self,
        position: Point<Pixels>,
        cx: &mut gpui::Context<Self>,
    ) {
        if !self.selecting {
            return;
        }
        let Some(cell) = self.cell_at_position(position) else {
            return;
        };
        let Some(mut selection) = self.selection else {
            return;
        };
        if selection.head == cell {
            return;
        }
        selection.head = cell;
        self.selection = Some(selection);
        cx.notify();
    }

    /// ドラッグを終える。移動の無い単純なクリックは選択を残さない。
    pub(super) fn finish_selection(&mut self, cx: &mut gpui::Context<Self>) {
        if !self.selecting {
            return;
        }
        self.selecting = false;
        if self.selection.is_some_and(|selection| selection.is_empty()) {
            self.selection = None;
            cx.notify();
        }
    }

    pub(super) fn clear_selection(&mut self, cx: &mut gpui::Context<Self>) {
        if self.selection.take().is_some() {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use sf_protocol::terminal::TerminalSize;

    fn metrics() -> TerminalMetrics {
        TerminalMetrics {
            cell_width: gpui::px(10.0),
            row_height: gpui::px(20.0),
            font_family: "Test".into(),
            font_size: gpui::px(13.0),
        }
    }

    /// 文字を 1 セルずつ並べた行を作る。
    fn row(columns: u16, text: &str) -> TerminalRow {
        let mut row = TerminalRow::empty(columns);
        for (column, character) in text.chars().enumerate() {
            row.cells[column].text = character.to_string();
        }
        row
    }

    fn screen(rows: Vec<TerminalRow>) -> TerminalScreen {
        let mut screen = TerminalScreen::empty(TerminalSize::new(10, rows.len() as u16));
        screen.rows = rows;
        screen
    }

    fn pos(row: usize, column: u16) -> TerminalCellPos {
        TerminalCellPos { row, column }
    }

    #[test]
    fn cell_at_maps_the_pointer_to_the_cell_under_it() {
        let origin = gpui::point(gpui::px(100.0), gpui::px(50.0));
        for (offset, expected) in [
            (gpui::point(gpui::px(0.0), gpui::px(0.0)), pos(0, 0)),
            (gpui::point(gpui::px(9.0), gpui::px(19.0)), pos(0, 0)),
            (gpui::point(gpui::px(10.0), gpui::px(20.0)), pos(1, 1)),
            (gpui::point(gpui::px(35.0), gpui::px(41.0)), pos(2, 3)),
        ] {
            assert_eq!(
                cell_at(origin + offset, origin, &metrics(), 10, 5),
                expected,
                "offset {offset:?}"
            );
        }
    }

    #[test]
    fn cell_at_clamps_to_the_grid_for_pointer_outside_it() {
        let origin = gpui::point(gpui::px(100.0), gpui::px(50.0));
        // 左上の外側は先頭セル、右下の外側は最終セルへ寄せる。
        assert_eq!(
            cell_at(
                gpui::point(gpui::px(0.0), gpui::px(0.0)),
                origin,
                &metrics(),
                10,
                5
            ),
            pos(0, 0)
        );
        assert_eq!(
            cell_at(
                gpui::point(gpui::px(1_000.0), gpui::px(1_000.0)),
                origin,
                &metrics(),
                10,
                5
            ),
            pos(4, 9)
        );
    }

    #[test]
    fn backwards_drag_selects_the_same_range_as_forwards() {
        let forwards = TerminalSelection {
            anchor: pos(0, 8),
            head: pos(2, 3),
        };
        let backwards = TerminalSelection {
            anchor: pos(2, 3),
            head: pos(0, 8),
        };
        for (index, expected) in [(0, (8, 9)), (1, (0, 9)), (2, (0, 3))] {
            assert_eq!(forwards.columns_in_row(index, 10), Some(expected));
            assert_eq!(backwards.columns_in_row(index, 10), Some(expected));
        }
        assert_eq!(forwards.columns_in_row(3, 10), None);
    }

    #[test]
    fn selection_text_trims_line_ends_and_joins_rows() {
        let screen = screen(vec![row(10, "hello"), row(10, "bo"), row(10, "xy")]);
        let selection = TerminalSelection {
            anchor: pos(0, 2),
            head: pos(2, 3),
        };
        assert_eq!(selection_text(&screen, &selection), "llo\nbo\nxy");
    }

    #[test]
    fn selection_text_keeps_a_wrapped_row_on_one_line() {
        let mut wrapped = row(10, "abcdefghij");
        wrapped.wrapped = true;
        let joined = screen(vec![wrapped, row(10, "klm")]);
        let selection = TerminalSelection {
            anchor: pos(0, 0),
            head: pos(1, 0),
        };
        assert_eq!(selection_text(&joined, &selection), "abcdefghijk");
        // 折り返しでない行は改行する。
        let separate = screen(vec![row(10, "abcdefghij"), row(10, "klm")]);
        assert_eq!(selection_text(&separate, &selection), "abcdefghij\nk");
    }

    #[test]
    fn selection_text_includes_the_wide_character_behind_its_spacer() {
        // 全角 1 文字は 2 セルを占め、後ろのセルは width 0 の spacer になる。
        let mut row = row(10, "あ");
        row.cells[0].width = 2;
        row.cells[1].text = String::new();
        row.cells[1].width = 0;
        let screen = screen(vec![row]);
        // ドラッグ終端が spacer 側のセルでも、全角文字は欠けない。
        let selection = TerminalSelection {
            anchor: pos(0, 0),
            head: pos(0, 1),
        };
        assert_eq!(selection_text(&screen, &selection), "あ");
    }

    #[test]
    fn selection_text_reads_scrollback_rows_first() {
        let mut screen = screen(vec![row(10, "screen")]);
        screen.scrollback = vec![row(10, "older")];
        let selection = TerminalSelection {
            anchor: pos(0, 0),
            head: pos(0, 4),
        };
        assert_eq!(
            display_row(&screen, 0).map(TerminalRow::plain_text),
            Some("older     ".into())
        );
        assert_eq!(selection_text(&screen, &selection), "older");
    }
}
