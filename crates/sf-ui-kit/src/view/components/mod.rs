mod cell_grid;
mod content;
mod empty_state;
mod floating;
pub mod form;
mod icon;
mod icon_button;
mod menu;
mod overlay;
mod panel_ui;
mod popup;
mod row;
mod scroll;
mod search_input;
mod selectable_text;
mod separator;
mod surface;
mod text_surface;

pub use cell_grid::{
    CellGrid, CellGridColors, CellGridFrame, CellGridLineCache, CellGridMetrics, CellGridSource,
    cell_grid_row,
};
pub use content::{
    ButtonTone, TextStyle, badge, card, info_bar, outlined_card, tab_chip, text, text_button,
};
pub use empty_state::{panel_empty_state, panel_empty_state_element};
pub use floating::{floating_panel, floating_tree};
pub use icon::{FileIcon, FileIconId, Icon, IconAssets, IconName};
pub use icon_button::{
    ButtonSize, action_button, action_button_with_id, bar_button, button, header_button,
    icon_button,
};
pub use menu::{Menu, MenuEntry, MenuItemSpec, TreeItem};
pub use overlay::{dialog_card, modal_backdrop, toast};
pub use panel_ui::{
    PanelDialog, PanelInputKey, PanelUiInputs, panel_items, panel_menu_entries, panel_text_value,
    panel_ui, panel_ui_with_inputs,
};
pub use popup::{Popup, PopupPlacement, PopupScope};
pub use row::{hover_row, selectable_row};
#[cfg(all(debug_assertions, not(target_family = "wasm")))]
pub use scroll::scroll_surface;
pub use scroll::{ScrollState, scroll_items_viewport, scroll_viewport};
pub use search_input::{SearchInput, SearchInputEvent};
pub use selectable_text::{SelectableText, SelectableTextEvent};
pub use separator::separator;
pub use sf_protocol::extension_ui::ScrollAxis;
pub use surface::{
    SurfaceVariant, panel_content, panel_content_with, panel_header, panel_surface, surface,
};
pub use text_surface::{
    LINE_HEIGHT, LineLayout, TextSurface, TextSurfaceSource, byte_for_char, caret_bounds,
    index_for_position, line_start_char,
};
