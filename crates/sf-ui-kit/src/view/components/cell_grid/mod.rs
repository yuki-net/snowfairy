use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, Element, ElementId, Entity, GlobalElementId, Hsla, InspectorElementId, LayoutId,
    PaintQuad, Pixels, Point, ShapedLine, SharedString, Style, TextRun, UnderlineStyle, Window,
    fill, point, px, relative, size,
};
use sf_protocol::terminal::TerminalRow;

mod colors;
mod source;
#[cfg(test)]
mod tests;
use self::colors::*;
pub use self::source::{CellGridFrame, CellGridMetrics, CellGridSource, cell_grid_row};

/// キャッシュする shaped line の総数。超えたら丸ごと捨てて作り直す。
const MAX_CACHED_SHAPED_LINES: usize = 8_192;
/// 下線の太さ。従来の `underline()` と同じ見た目に寄せる。
const UNDERLINE_THICKNESS: Pixels = px(1.0);
/// セル境界と glyph 位置の一致判定に使う許容差。
const CELL_ALIGNMENT_TOLERANCE: f32 = 0.01;

/// 端末のセル描画に使う既定色。テーマ変更はキーに含まれるので自動で再 shape される。
#[derive(Clone, Copy)]
pub struct CellGridColors {
    pub foreground: gpui::Rgba,
    pub background: gpui::Rgba,
    pub selection: gpui::Rgba,
}

/// 表示範囲の行を直接 paint する Element。
///
/// 行は `source` から借用したまま扱い、セルごとの Element を組み立てない。
pub struct CellGrid<S: CellGridSource> {
    pub source: Entity<S>,
    pub metrics: CellGridMetrics,
    pub range: Range<usize>,
    pub colors: CellGridColors,
}

struct TerminalLine {
    layout: Rc<TerminalLineLayout>,
    origin: Point<Pixels>,
    backgrounds: Vec<PaintQuad>,
}

/// 行の描画方法。セル境界と glyph 位置が揃う行は 1 本の shaped line で描く。
enum TerminalLineLayout {
    Whole(Box<ShapedLine>),
    Cells(Vec<CellLine>),
}

struct CellLine {
    shaped: ShapedLine,
    column: u32,
}

impl TerminalLineLayout {
    fn shaped_line_count(&self) -> usize {
        match self {
            Self::Whole(_) => 1,
            Self::Cells(cells) => cells.len(),
        }
    }
}

pub struct TerminalPrepaint {
    lines: Vec<TerminalLine>,
}

impl<S: CellGridSource> gpui::IntoElement for CellGrid<S> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<S: CellGridSource> Element for CellGrid<S> {
    type RequestLayoutState = ();
    type PrepaintState = TerminalPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height =
            px(self.metrics.row_height.to_f64() as f32 * self.range.len() as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let metrics = self.metrics.clone();
        let range = self.range.clone();
        let colors = self.colors;
        let left = bounds.left();
        let top = bounds.top();
        let mut lines = Vec::with_capacity(range.len());

        // render 中の clone を避けるため、表示行は entity から直接読む。
        // shaped line のキャッシュだけを書き換える。
        self.source.update(cx, |source, _| {
            source.with_grid_frame(&mut |frame| {
                for (offset, absolute) in range.clone().enumerate() {
                    let Some(row) = cell_grid_row(frame.screen, absolute) else {
                        continue;
                    };
                    let key = line_key(row, &metrics, colors);
                    let layout = frame.cache.layout(window, &metrics, key);
                    let origin = point(
                        left,
                        top + px(offset as f32 * metrics.row_height.to_f64() as f32),
                    );
                    let mut backgrounds = background_quads(row, origin, &metrics, colors);
                    let columns = row.cells.len() as u16;
                    if let Some((start, end)) = (frame.selected_columns)(absolute, columns) {
                        backgrounds.push(background_quad(
                            origin,
                            u32::from(start),
                            u32::from(end - start) + 1,
                            &metrics,
                            colors.selection,
                        ));
                    }
                    lines.push(TerminalLine {
                        layout,
                        origin,
                        backgrounds,
                    });
                }
            });
        });

        TerminalPrepaint { lines }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let row_height = self.metrics.row_height;
        let cell_width = f32::from(self.metrics.cell_width);
        for line in &mut prepaint.lines {
            for background in line.backgrounds.drain(..) {
                window.paint_quad(background);
            }
            match &*line.layout {
                TerminalLineLayout::Whole(shaped) => {
                    crate::gpui_compat::paint_line(shaped, line.origin, row_height, window, cx);
                }
                TerminalLineLayout::Cells(cells) => {
                    for cell in cells {
                        let origin = point(
                            line.origin.x + px(cell.column as f32 * cell_width),
                            line.origin.y,
                        );
                        crate::gpui_compat::paint_line(
                            &cell.shaped,
                            origin,
                            row_height,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    }
}

/// 行内容のキャッシュ。セル境界と glyph 位置が揃う行だけ 1 本の shaped line にする。
#[derive(Default)]
pub struct CellGridLineCache {
    layouts: HashMap<TerminalLineKey, Rc<TerminalLineLayout>>,
    shaped_lines: usize,
}

impl CellGridLineCache {
    /// フォント設定の変更など、キーに含めていない条件が変わったときに捨てる。
    pub fn clear(&mut self) {
        self.layouts.clear();
        self.shaped_lines = 0;
    }

    fn layout(
        &mut self,
        window: &Window,
        metrics: &CellGridMetrics,
        key: TerminalLineKey,
    ) -> Rc<TerminalLineLayout> {
        if let Some(layout) = self.layouts.get(&key) {
            return layout.clone();
        }
        let layout = Rc::new(build_layout(window, metrics, &key));
        let added = layout.shaped_line_count();
        if self.shaped_lines + added > MAX_CACHED_SHAPED_LINES {
            self.clear();
        }
        self.shaped_lines += added;
        self.layouts.insert(key, layout.clone());
        layout
    }
}

#[derive(PartialEq, Eq, Hash)]
struct TerminalLineKey {
    font_family: SharedString,
    font_size_bits: u32,
    /// セル境界の計算に使う幅。変わると配置も変わるのでキーに含める。
    cell_width_bits: u32,
    text: String,
    cells: Vec<TerminalCellKey>,
}

impl TerminalLineKey {
    /// 隣接する同じスタイルのセルを 1 つの run にまとめる。
    fn runs(&self) -> Vec<TerminalRun> {
        let mut runs: Vec<TerminalRun> = Vec::new();
        for cell in &self.cells {
            let run = cell.run();
            match runs.last_mut() {
                Some(last) if last.same_style(&run) => last.len += run.len,
                _ => runs.push(run),
            }
        }
        runs
    }
}

/// セル 1 つ分の表示情報。文字列は `TerminalLineKey::text` の byte 範囲で参照する。
#[derive(PartialEq, Eq, Hash)]
struct TerminalCellKey {
    byte_len: usize,
    width: u8,
    color: u32,
    bold: bool,
    italic: bool,
    underline: bool,
}

impl TerminalCellKey {
    fn run(&self) -> TerminalRun {
        TerminalRun {
            len: self.byte_len,
            color: self.color,
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct TerminalRun {
    len: usize,
    color: u32,
    bold: bool,
    italic: bool,
    underline: bool,
}

mod text_run_layout;
use text_run_layout::*;
