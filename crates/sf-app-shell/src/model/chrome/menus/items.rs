use super::*;

pub const MENU_ITEMS: &[BuiltinMenuItem] = &[
    item!(
        "save",
        File,
        "menu.file.save",
        Some(crate::model::ids::COMMAND_SAVE_DOCUMENT),
        0
    ),
    item!(
        "save-as",
        File,
        "menu.file.save-as",
        Some(crate::model::ids::COMMAND_SAVE_AS),
        1
    ),
    item!(
        "new-file",
        File,
        "menu.file.new-file",
        Some(crate::model::ids::COMMAND_NEW_DOCUMENT),
        2,
        sep
    ),
    item!(
        "new-folder",
        File,
        "menu.file.new-folder",
        Some(crate::model::ids::COMMAND_NEW_FOLDER),
        3,
        none
    ),
    item!(
        "new-window",
        File,
        "menu.file.new-window",
        Some(crate::model::ids::COMMAND_NEW_WINDOW),
        4,
        hint "Ctrl+Shift+N"
    ),
    item!(
        "open-project",
        File,
        "menu.file.open-project",
        Some(crate::model::ids::COMMAND_OPEN_WORKSPACE),
        5,
        sep hint "Ctrl+O"
    ),
    item!(
        "open-file",
        File,
        "menu.file.open-file",
        Some(crate::model::ids::COMMAND_OPEN_DOCUMENT),
        6,
        none
    ),
    item!("open-recent", File, "menu.file.open-recent", None, 7, none),
    item!(
        "connect-host",
        File,
        "menu.file.connect-host",
        Some(crate::model::ids::COMMAND_CONNECT_HOST),
        8,
        sep none
    ),
    item!(
        "close-project",
        File,
        "menu.file.close-project",
        Some(crate::model::ids::COMMAND_CLOSE_PROJECT),
        9,
        sep none
    ),
    item!(
        "close-window",
        File,
        "menu.file.close-window",
        Some(crate::model::ids::COMMAND_CLOSE_WINDOW),
        10,
        hint "Ctrl+Shift+F4"
    ),
    item!(
        "undo",
        Edit,
        "menu.edit.undo",
        Some(crate::model::ids::COMMAND_UNDO),
        0
    ),
    item!(
        "redo",
        Edit,
        "menu.edit.redo",
        Some(crate::model::ids::COMMAND_REDO),
        1
    ),
    item!(
        "cut",
        Edit,
        "menu.edit.cut",
        Some(crate::model::ids::COMMAND_CUT),
        2,
        sep hint "Ctrl+X"
    ),
    item!(
        "copy",
        Edit,
        "menu.edit.copy",
        Some(crate::model::ids::COMMAND_COPY),
        3,
        hint "Ctrl+C"
    ),
    item!(
        "paste",
        Edit,
        "menu.edit.paste",
        Some(crate::model::ids::COMMAND_PASTE),
        4,
        hint "Ctrl+V"
    ),
    item!(
        "toggle-left-zone",
        View,
        "menu.view.left-panel",
        Some(crate::model::ids::COMMAND_TOGGLE_LEFT_ZONE),
        0,
        none
    ),
    item!(
        "toggle-bottom-zone",
        View,
        "menu.view.bottom-panel",
        Some(crate::model::ids::COMMAND_TOGGLE_BOTTOM_ZONE),
        1
    ),
    item!(
        "toggle-right-zone",
        View,
        "menu.view.right-panel",
        Some(crate::model::ids::COMMAND_TOGGLE_RIGHT_ZONE),
        2,
        none
    ),
    item!(
        "panel-controls",
        View,
        "menu.view.panel-controls",
        Some(crate::model::ids::COMMAND_TOGGLE_PANEL_CONTROLS),
        3,
        none
    ),
    item!(
        "command-palette",
        View,
        "menu.view.command-palette",
        None,
        4,
        sep none
    ),
    item!(
        "customize-chrome",
        View,
        "menu.view.customize",
        Some(crate::model::ids::COMMAND_CUSTOMIZE_CHROME),
        5,
        sep none
    ),
    item!(
        "cycle-tab-display",
        View,
        "menu.view.tab-display",
        Some(crate::model::ids::COMMAND_CYCLE_TAB_DISPLAY),
        6
    ),
    item!(
        "toggle-sidebar-columns",
        View,
        "menu.view.sidebar-columns",
        Some(crate::model::ids::COMMAND_TOGGLE_SIDEBAR_COLUMNS),
        7,
        none
    ),
    item!(
        "new-window",
        Window,
        "menu.window.new-window",
        Some(crate::model::ids::COMMAND_NEW_WINDOW),
        0,
        hint "Ctrl+Shift+N"
    ),
    item!(
        "close-window",
        Window,
        "menu.window.close-window",
        Some(crate::model::ids::COMMAND_CLOSE_WINDOW),
        1,
        hint "Ctrl+Shift+F4"
    ),
    item!(
        "switch-window",
        Window,
        "menu.window.switch-window",
        None,
        2,
        sep none
    ),
    item!(
        "toggle-devtool",
        Help,
        "menu.help.toggle-devtool",
        Some(crate::model::ids::COMMAND_TOGGLE_DEVTOOL),
        0,
        hint "F12"
    ),
    item!(
        "keyboard-shortcuts",
        Help,
        "menu.help.shortcuts",
        None,
        1,
        sep none
    ),
    item!(
        "documentation",
        Help,
        "menu.help.documentation",
        None,
        2,
        none
    ),
    item!("about", Help, "menu.help.about", None, 3, none),
];

pub fn menu_items(menu: HeaderMenuSection) -> Vec<&'static BuiltinMenuItem> {
    let mut items = MENU_ITEMS
        .iter()
        .filter(|item| item.menu == menu)
        .collect::<Vec<_>>();
    items.sort_by_key(|item| item.order);
    items
}
