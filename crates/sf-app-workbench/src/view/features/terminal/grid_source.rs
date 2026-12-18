//! セル格子へ表示中の Terminal の行を貸す。

use sf_ui_kit::components::{CellGridFrame, CellGridSource};

use super::TerminalFeature;

impl CellGridSource for TerminalFeature {
    fn with_grid_frame(&mut self, frame: &mut dyn FnMut(CellGridFrame<'_>)) {
        let active = self.active_id();
        let Some(screen) = active.as_ref().and_then(|id| {
            self.terminals
                .iter()
                .find(|terminal| &terminal.id == id)
                .map(|terminal| &terminal.screen)
        }) else {
            return;
        };
        let selection = self.selection;
        let selected_columns = move |row: usize, columns: u16| {
            selection.and_then(|selection| selection.columns_in_row(row, columns))
        };
        frame(CellGridFrame {
            screen,
            cache: &mut self.line_cache,
            selected_columns: &selected_columns,
        });
    }
}
