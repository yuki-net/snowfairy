use gpui::{Pixels, px};

pub mod spacing {
    use super::*;

    pub const NONE: Pixels = px(0.0);
    pub const XXS: Pixels = px(2.0);
    pub const XS: Pixels = px(4.0);
    pub const SM: Pixels = px(8.0);
    pub const MD: Pixels = px(12.0);
    pub const LG: Pixels = px(16.0);
    pub const XL: Pixels = px(20.0);
    pub const GAP: Pixels = px(8.0);

    // 用途別セマンティックエイリアス
    /// Panel本文と内容の間に常時確保する左右余白。既存Panelの左右余白に合わせる。
    pub const PANEL_CONTENT_X: Pixels = MD;
}

pub mod popup_gap {
    use super::*;

    pub const ATTACHED: Pixels = px(0.0);
    pub const FLOATING: Pixels = px(1.0);
}

pub mod radius {
    use super::*;

    pub const NONE: Pixels = px(0.0);
    pub const XS: Pixels = px(4.0);
    pub const SM: Pixels = px(6.0);
    pub const MD: Pixels = px(8.0);
    pub const LG: Pixels = px(12.0);
    pub const FULL: Pixels = px(9999.0);

    // 用途別セマンティックエイリアス
    pub const INSET: Pixels = XS;
    pub const BUTTON: Pixels = px(5.0);
    pub const CONTROL: Pixels = px(6.0);
    pub const TAB: Pixels = px(6.0);
    pub const MENU: Pixels = px(7.0);
    pub const MENU_ITEM: Pixels = XS;
    pub const POPOVER: Pixels = MENU;
    pub const PANEL: Pixels = MD;
    pub const SURFACE: Pixels = MD;
    pub const PANEL_RING: Pixels = LG;
}

pub mod size {
    use super::*;

    pub const TITLE_BAR_HEIGHT: Pixels = px(40.0);
    pub const PANEL_HEADER_HEIGHT: Pixels = px(34.0);
    pub const TAB_HEIGHT: Pixels = px(26.0);
    pub const COMPACT_ROW_HEIGHT: Pixels = px(24.0);
    pub const NAV_ROW_HEIGHT: Pixels = px(27.0);
    pub const MENU_ROW_HEIGHT: Pixels = px(30.0);
    pub const TREE_INDENT: Pixels = px(16.0);
    pub const NAV_INDENT: Pixels = px(20.0);
    pub const PANEL_INSET: Pixels = px(4.0);
    pub const DEFAULT_WINDOW_WIDTH: Pixels = px(1440.0);
    pub const DEFAULT_WINDOW_HEIGHT: Pixels = px(900.0);
    pub const STATUS_BAR_HEIGHT: Pixels = px(31.0);
    pub const HEADER_BUTTON: Pixels = px(28.0);
    pub const HEADER_ICON: Pixels = px(18.0);
    pub const BUTTON_2XS: Pixels = px(16.0);
    pub const BUTTON_XS: Pixels = px(22.0);
    pub const BUTTON_SM: Pixels = px(25.0);
    pub const BUTTON_MD: Pixels = px(28.0);
    pub const BUTTON_FIELD: Pixels = px(32.0);
    pub const ICON_SM: Pixels = px(12.0);
    pub const ICON_MD: Pixels = px(16.0);
    pub const SCROLLBAR: Pixels = px(8.0);
    pub const PANEL_SCROLLBAR: Pixels = px(10.0);
    pub const WINDOW_CONTROL_WIDTH: Pixels = px(46.0);
    pub const WINDOW_RESIZE_BORDER: Pixels = px(4.0);
    pub const TOOL_ISLAND_WIDTH: Pixels = px(260.0);
    pub const SIDE_PANEL_WIDTH: Pixels = px(310.0);
    pub const BOTTOM_PANEL_HEIGHT: Pixels = px(196.0);
    pub const PANEL_MIN_WIDTH: Pixels = px(200.0);
    pub const PANEL_MIN_HEIGHT: Pixels = px(150.0);
    pub const INLINE_HEIGHT: Pixels = px(18.0);
    pub const SWATCH_SIZE: Pixels = px(18.0);
    pub const SWATCH_RING: Pixels = px(26.0);
    pub const MARKDOWN_CONTROLS_WIDTH: Pixels = px(30.0);
    pub const MARKDOWN_CONTROLS_HOVER_WIDTH: Pixels = px(82.0);
    pub const NARROW_PANEL_WIDTH: Pixels = px(230.0);
    pub const WELCOME_CONTENT_WIDTH: Pixels = px(760.0);
    pub const WORKBENCH_BLOCK_WIDTH: Pixels = px(724.0);
    pub const WORKBENCH_WIDE_BLOCK_WIDTH: Pixels = px(754.0);
    pub const WORKBENCH_NAV_WIDTH: Pixels = px(200.0);
    pub const WORKBENCH_DETAIL_WIDTH: Pixels = px(500.0);
    pub const DIALOG_FIT_MAX_WIDTH: Pixels = px(480.0);
    pub const DIALOG_SM_WIDTH: Pixels = px(400.0);
    pub const DIALOG_MD_WIDTH: Pixels = px(440.0);
    pub const DIALOG_LG_WIDTH: Pixels = px(520.0);
    pub const USAGE_BOARD_WIDTH: Pixels = px(720.0);
    pub const CUSTOMIZE_CONTENT_WIDTH: Pixels = px(560.0);
    pub const SHORTCUT_PICKER_WIDTH: Pixels = px(380.0);
    pub const SHORTCUT_PICKER_TOP: Pixels = px(70.0);
    pub const SHORTCUT_PICKER_OFFSET: Pixels = px(190.0);
    pub const TOAST_WIDTH: Pixels = px(360.0);
    pub const ACTION_BUTTON_WIDTH: Pixels = px(70.0);
    pub const TERMINAL_CARET_HEIGHT: Pixels = px(15.0);
    pub const TERMINAL_CARET_OFFSET: Pixels = px(3.0);
    pub const TAB_GAP: Pixels = px(3.0);
    pub const EDITOR_BOTTOM_SPACE: Pixels = px(100.0);
    pub const DRAG_PREVIEW_WIDTH: Pixels = px(192.0);
    pub const QUOTA_POPOVER_WIDTH: Pixels = px(288.0);
    pub const EMPTY_HINT_WIDTH: Pixels = px(300.0);
}

pub mod typography {
    use super::*;

    pub const FONT_XXS: Pixels = px(9.0);
    pub const FONT_XS: Pixels = px(10.0);
    pub const FONT_CAPTION: Pixels = px(11.0);
    pub const FONT_SM: Pixels = px(12.0);
    pub const FONT_BODY: Pixels = px(13.0);
    pub const FONT_MD: Pixels = px(14.0);
    pub const FONT_HEADING: Pixels = px(15.0);
    pub const FONT_LG: Pixels = px(16.0);
    pub const FONT_XL: Pixels = px(18.0);
    pub const FONT_TITLE: Pixels = px(20.0);
    pub const FONT_2XL: Pixels = px(24.0);
    pub const FONT_MENU: Pixels = FONT_BODY;

    pub const LINE_HEIGHT_XXS: Pixels = px(14.0);
    pub const LINE_HEIGHT_XS: Pixels = px(14.0);
    pub const LINE_HEIGHT_CAPTION: Pixels = px(16.0);
    pub const LINE_HEIGHT_SM: Pixels = px(16.0);
    pub const LINE_HEIGHT_BODY: Pixels = px(20.0);
    pub const LINE_HEIGHT_MD: Pixels = px(20.0);
    pub const LINE_HEIGHT_HEADING: Pixels = px(22.0);
    pub const LINE_HEIGHT_LG: Pixels = px(24.0);
    pub const LINE_HEIGHT_XL: Pixels = px(28.0);
    pub const LINE_HEIGHT_TITLE: Pixels = px(28.0);
    pub const LINE_HEIGHT_2XL: Pixels = px(32.0);
    pub const LINE_HEIGHT_MENU: Pixels = px(18.0);
}

pub mod z_index {
    pub const DOCK: i32 = 5;
    pub const FOOTER: i32 = 6;
    pub const TOOLBAR_DROP: i32 = 10;
    pub const EDITOR_GUTTER: i32 = 15;
    pub const HEADER: i32 = 20;
    pub const MARKDOWN_CONTROLS: i32 = 20;
    pub const RAIL: i32 = 25;
    pub const ZONE_HANDLE: i32 = 26;
    pub const DROP_PREVIEW: i32 = 30;
    pub const FULLSCREEN_TARGET: i32 = 40;
    pub const POPUP: i32 = 1000;
    pub const TOAST: i32 = 1100;
    pub const SHORTCUT_PICKER: i32 = 1170;
    pub const MODAL: i32 = 1200;
    pub const DRAG_PREVIEW: i32 = 1400;
    pub const TOOLTIP: i32 = 1500;
    pub const CINEMA: i32 = 2000;
}

pub mod motion {
    pub const FAST_MS: u64 = 120;
    pub const NORMAL_MS: u64 = 150;
}
