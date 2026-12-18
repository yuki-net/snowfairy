//! セル格子に渡す寸法と、表示行の借用元。

use gpui::{Pixels, px};
use sf_protocol::terminal::{TerminalRow, TerminalScreen};

use super::CellGridLineCache;

/// セル格子の描画に使う寸法。フォント計測から求める。
#[derive(Clone)]
pub struct CellGridMetrics {
    pub cell_width: Pixels,
    pub row_height: Pixels,
    pub font_family: gpui::SharedString,
    pub font_size: Pixels,
}

impl CellGridMetrics {
    /// 表示だけを拡大・縮小した寸法。PTY のサイズ計算には使わない。
    pub fn scaled(&self, factor: f32) -> Self {
        if !factor.is_finite() || (factor - 1.0).abs() < f32::EPSILON {
            return self.clone();
        }
        let scale = |value: Pixels| px(value.to_f64() as f32 * factor);
        Self {
            cell_width: scale(self.cell_width),
            row_height: scale(self.row_height),
            font_family: self.font_family.clone(),
            font_size: scale(self.font_size),
        }
    }
}

/// 1 回の描画で借りる表示行・キャッシュ・選択範囲。
pub struct CellGridFrame<'a> {
    pub screen: &'a TerminalScreen,
    pub cache: &'a mut CellGridLineCache,
    /// 表示行（scrollback を含む通し番号）と列数から、選択中の列範囲を返す。
    pub selected_columns: &'a dyn Fn(usize, u16) -> Option<(u16, u16)>,
}

/// セル格子に表示行を貸す Entity。
pub trait CellGridSource: 'static {
    /// 表示する画面があれば `frame` を 1 回呼ぶ。
    fn with_grid_frame(&mut self, frame: &mut dyn FnMut(CellGridFrame<'_>));
}

/// scrollback を含む通し番号で表示行を返す。
pub fn cell_grid_row(screen: &TerminalScreen, index: usize) -> Option<&TerminalRow> {
    let scrollback = screen.scrollback.len();
    if index < scrollback {
        screen.scrollback.get(index)
    } else {
        screen.rows.get(index - scrollback)
    }
}
