use super::*;

impl TerminalRun {
    pub(super) fn same_style(&self, other: &Self) -> bool {
        self.color == other.color
            && self.bold == other.bold
            && self.italic == other.italic
            && self.underline == other.underline
    }

    pub(super) fn to_text_run(self, metrics: &CellGridMetrics) -> TextRun {
        let mut font = gpui::font(metrics.font_family.clone());
        if self.bold {
            font.weight = gpui::FontWeight::BOLD;
        }
        if self.italic {
            font.style = gpui::FontStyle::Italic;
        }
        let color = Hsla::from(gpui::rgba(self.color));
        TextRun {
            len: self.len,
            font,
            color,
            background_color: None,
            underline: self.underline.then_some(UnderlineStyle {
                thickness: UNDERLINE_THICKNESS,
                color: Some(color),
                wavy: false,
            }),
            strikethrough: None,
        }
    }
}

/// 行全体を shape し、セル境界と一致するなら 1 本の line で描く。
/// 一致しない行（ワイド文字やフォールバック glyph など）はセル単位に分けて
/// セル幅の位置へ描き、背景 quad やカーソルとずれないようにする。
pub(super) fn build_layout(
    window: &Window,
    metrics: &CellGridMetrics,
    key: &TerminalLineKey,
) -> TerminalLineLayout {
    let runs = key
        .runs()
        .iter()
        .map(|run| run.to_text_run(metrics))
        .collect::<Vec<_>>();
    let shaped = window.text_system().shape_line(
        SharedString::from(key.text.clone()),
        metrics.font_size,
        &runs,
        None,
    );
    if boundaries_aligned(&shaped, &key.cells, metrics.cell_width) {
        return TerminalLineLayout::Whole(Box::new(shaped));
    }

    let mut cells = Vec::new();
    let mut column = 0u32;
    let mut byte = 0usize;
    for cell in &key.cells {
        let text = &key.text[byte..byte + cell.byte_len];
        // 空白だけのセルは描く文字がない。下線は見えるので残す。
        if text != " " || cell.underline {
            let run = cell.run().to_text_run(metrics);
            let shaped = window.text_system().shape_line(
                SharedString::from(text.to_owned()),
                metrics.font_size,
                &[run],
                None,
            );
            cells.push(CellLine { shaped, column });
        }
        byte += cell.byte_len;
        column += u32::from(cell.width);
    }
    TerminalLineLayout::Cells(cells)
}

/// 各行のセル開始位置・終端が、glyph の advance と一致するか確認する。
pub(super) fn boundaries_aligned(
    shaped: &ShapedLine,
    cells: &[TerminalCellKey],
    cell_width: Pixels,
) -> bool {
    let cell_width = f32::from(cell_width);
    let mut byte = 0usize;
    let mut column = 0u32;
    for cell in cells {
        let expected = column as f32 * cell_width;
        let actual = f32::from(shaped.x_for_index(byte));
        if (actual - expected).abs() > CELL_ALIGNMENT_TOLERANCE {
            return false;
        }
        byte += cell.byte_len;
        column += u32::from(cell.width);
    }
    let expected = column as f32 * cell_width;
    let actual = f32::from(shaped.x_for_index(byte));
    (actual - expected).abs() <= CELL_ALIGNMENT_TOLERANCE
}

/// 行の表示内容をキーにする。空白セルも含めて従来と同じ文字列・スタイルを作る。
pub(super) fn line_key(
    row: &TerminalRow,
    metrics: &CellGridMetrics,
    colors: CellGridColors,
) -> TerminalLineKey {
    let mut text = String::new();
    let mut cells = Vec::with_capacity(row.cells.len());
    for cell in &row.cells {
        // ワイド文字の spacer (width 0) は前のセルが文字を持つ。
        if cell.width == 0 {
            continue;
        }
        let piece = if cell.text.is_empty() {
            " "
        } else {
            cell.text.as_str()
        };
        text.push_str(piece);
        cells.push(TerminalCellKey {
            byte_len: piece.len(),
            width: cell.width,
            color: u32::from(foreground(cell, colors)),
            bold: cell.bold,
            italic: cell.italic,
            underline: cell.underline,
        });
    }
    TerminalLineKey {
        font_family: metrics.font_family.clone(),
        font_size_bits: f32::from(metrics.font_size).to_bits(),
        cell_width_bits: f32::from(metrics.cell_width).to_bits(),
        text,
        cells,
    }
}

/// セルの背景を、同じ色が続く範囲ごとの quad にする。
pub(super) fn background_quads(
    row: &TerminalRow,
    origin: Point<Pixels>,
    metrics: &CellGridMetrics,
    colors: CellGridColors,
) -> Vec<PaintQuad> {
    let mut quads = Vec::new();
    let mut column = 0u32;
    let mut current: Option<(u32, u32, gpui::Rgba)> = None;

    for cell in &row.cells {
        let next = background(cell, colors);
        match (current, next) {
            (Some((start, width, color)), Some(next)) if color == next => {
                current = Some((start, width + u32::from(cell.width), color));
            }
            (current_run, next) => {
                if let Some((start, width, color)) = current_run {
                    quads.push(background_quad(origin, start, width, metrics, color));
                }
                current = next.map(|color| (column, u32::from(cell.width), color));
            }
        }
        column += u32::from(cell.width);
    }
    if let Some((start, width, color)) = current {
        quads.push(background_quad(origin, start, width, metrics, color));
    }
    quads
}

pub(super) fn background_quad(
    origin: Point<Pixels>,
    start: u32,
    width: u32,
    metrics: &CellGridMetrics,
    color: gpui::Rgba,
) -> PaintQuad {
    let cell_width = metrics.cell_width.to_f64() as f32;
    fill(
        Bounds::new(
            point(origin.x + px(start as f32 * cell_width), origin.y),
            size(px(width as f32 * cell_width), metrics.row_height),
        ),
        color,
    )
}
