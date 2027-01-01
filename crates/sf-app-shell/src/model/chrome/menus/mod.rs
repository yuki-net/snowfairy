//! メニュー宣言。

use sf_protocol::extension_ui::{MenuDeclaration, MenuItemDeclaration};

use crate::HeaderMenuSection;

pub struct BuiltinMenu {
    pub id: HeaderMenuSection,
    pub label: &'static str,
    pub icon: &'static str,
    pub order: i32,
}

impl BuiltinMenu {
    pub fn declaration(&self) -> MenuDeclaration {
        MenuDeclaration {
            id: menu_name(self.id).into(),
            label: self.label.into(),
            icon: self.icon.into(),
            order: self.order,
        }
    }
}

pub const BUILTIN_MENUS: &[BuiltinMenu] = &[
    BuiltinMenu {
        id: HeaderMenuSection::File,
        label: "menu.file",
        icon: "files",
        order: 0,
    },
    BuiltinMenu {
        id: HeaderMenuSection::Edit,
        label: "menu.edit",
        icon: "pencil",
        order: 1,
    },
    BuiltinMenu {
        id: HeaderMenuSection::View,
        label: "menu.view",
        icon: "panel",
        order: 2,
    },
    BuiltinMenu {
        id: HeaderMenuSection::Window,
        label: "menu.window",
        icon: "app-window",
        order: 3,
    },
    BuiltinMenu {
        id: HeaderMenuSection::Help,
        label: "menu.help",
        icon: "help",
        order: 4,
    },
];

pub fn menu(id: HeaderMenuSection) -> Option<&'static BuiltinMenu> {
    BUILTIN_MENUS.iter().find(|menu| menu.id == id)
}

/// メニューのショートカット表示元。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuShortcut {
    /// Keymap の解決結果を使う。
    Keymap,
    /// Keymap に Binding が無い従来の表示値を維持する。
    Hint(&'static str),
    /// ショートカットを表示しない。
    None,
}

/// メニュー項目。`command` が無い項目は無効表示にする。
pub struct BuiltinMenuItem {
    pub id: &'static str,
    pub menu: HeaderMenuSection,
    pub label: &'static str,
    pub command: Option<&'static str>,
    pub order: i32,
    pub separator_before: bool,
    pub shortcut: MenuShortcut,
}

impl BuiltinMenuItem {
    pub fn declaration(&self) -> MenuItemDeclaration {
        MenuItemDeclaration {
            id: self.id.into(),
            menu: menu_name(self.menu).into(),
            label: self.label.into(),
            command: self.command.map(Into::into),
            order: self.order,
            separator_before: self.separator_before,
            shortcut_hint: match self.shortcut {
                MenuShortcut::Hint(hint) => Some(hint.into()),
                MenuShortcut::Keymap | MenuShortcut::None => None,
            },
            icon: None,
            indent: 0,
            selected: false,
            visibility: Default::default(),
            enabled: Default::default(),
        }
    }
}

pub fn menu_section(id: &str) -> Option<HeaderMenuSection> {
    match id {
        "file" => Some(HeaderMenuSection::File),
        "edit" => Some(HeaderMenuSection::Edit),
        "view" => Some(HeaderMenuSection::View),
        "window" => Some(HeaderMenuSection::Window),
        "help" => Some(HeaderMenuSection::Help),
        _ => None,
    }
}

pub fn menu_name(menu: HeaderMenuSection) -> &'static str {
    match menu {
        HeaderMenuSection::File => "file",
        HeaderMenuSection::Edit => "edit",
        HeaderMenuSection::View => "view",
        HeaderMenuSection::Window => "window",
        HeaderMenuSection::Help => "help",
    }
}

macro_rules! item {
    ($id:literal, $menu:ident, $label:literal, $command:expr, $order:literal) => {
        BuiltinMenuItem {
            id: $id,
            menu: HeaderMenuSection::$menu,
            label: $label,
            command: $command,
            order: $order,
            separator_before: false,
            shortcut: MenuShortcut::Keymap,
        }
    };
    ($id:literal, $menu:ident, $label:literal, $command:expr, $order:literal, sep) => {
        BuiltinMenuItem {
            separator_before: true,
            ..item!($id, $menu, $label, $command, $order)
        }
    };
    ($id:literal, $menu:ident, $label:literal, $command:expr, $order:literal, none) => {
        BuiltinMenuItem {
            shortcut: MenuShortcut::None,
            ..item!($id, $menu, $label, $command, $order)
        }
    };
    ($id:literal, $menu:ident, $label:literal, $command:expr, $order:literal, hint $hint:literal) => {
        BuiltinMenuItem {
            shortcut: MenuShortcut::Hint($hint),
            ..item!($id, $menu, $label, $command, $order)
        }
    };
    ($id:literal, $menu:ident, $label:literal, $command:expr, $order:literal, sep none) => {
        BuiltinMenuItem {
            separator_before: true,
            ..item!($id, $menu, $label, $command, $order, none)
        }
    };
    ($id:literal, $menu:ident, $label:literal, $command:expr, $order:literal, sep hint $hint:literal) => {
        BuiltinMenuItem {
            separator_before: true,
            ..item!($id, $menu, $label, $command, $order, hint $hint)
        }
    };
}

mod items;
pub use items::{MENU_ITEMS, menu_items};

/// 設定メニューの項目。無効項目は将来の入口として残す。
pub struct BuiltinSettingsItem {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub enabled: bool,
    pub command: Option<&'static str>,
    /// 操作ではなく、接続中の Host と接続先を右側へ表示する行。
    pub connection: bool,
}

pub const SETTINGS_MENU_ITEMS: &[BuiltinSettingsItem] = &[
    BuiltinSettingsItem {
        id: "settings-menu-settings",
        label: "settings.title",
        icon: "settings",
        enabled: true,
        command: Some(crate::model::ids::COMMAND_OPEN_SETTINGS_PAGE),
        connection: false,
    },
    BuiltinSettingsItem {
        id: "settings-menu-keymap",
        label: "settings.menu.keymap",
        icon: "keyboard",
        enabled: true,
        command: Some(crate::model::ids::COMMAND_OPEN_KEYMAP_PAGE),
        connection: false,
    },
    BuiltinSettingsItem {
        id: "settings-menu-extensions",
        label: "settings.extensions.title",
        icon: "blocks",
        enabled: true,
        command: Some(crate::model::ids::COMMAND_OPEN_EXTENSIONS),
        connection: false,
    },
    BuiltinSettingsItem {
        id: "settings-menu-connection",
        label: "settings.menu.connection",
        icon: "globe",
        enabled: false,
        command: None,
        connection: true,
    },
];
