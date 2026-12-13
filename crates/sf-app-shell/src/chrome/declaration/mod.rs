//! コア機能が持つパネル外 UI の宣言。
//!
//! ラベル・必須アイコン・推奨位置・既定ショートカットをここに集約する。
//! 描画側と Keymap はこの表を読み、同じコマンドを別々に定義しない。

use sf_protocol::extension_ui::{
    ChromeItemDeclaration, ChromeSlotSource, CommandDeclaration, MenuDeclaration,
    MenuItemDeclaration, StaticChrome,
};

mod bar;
mod command_data;
mod commands;
pub use command_data::BUILTIN_COMMANDS;
pub use commands::{
    BuiltinCommand, builtin_chrome, command_declaration, default_shortcuts, find_command,
    is_invoke_command, validate,
};
mod menus;
mod registry;
mod tab_context;

pub use bar::{BuiltinChromeItem, BuiltinChromeSource, CHROME_ITEMS};
pub use menus::{
    BUILTIN_MENUS, BuiltinMenu, BuiltinMenuItem, BuiltinSettingsItem, MENU_ITEMS, MenuShortcut,
    SETTINGS_MENU_ITEMS, menu, menu_items, menu_name, menu_section,
};
pub use registry::ChromeRegistry;
pub use sf_protocol::extension_ui::CORE_OWNER;
pub use tab_context::{
    TAB_CONTEXT_ITEMS, TabContextAction, TabContextEnabled, TabContextItem, TabContextVisibility,
};
#[cfg(test)]
mod tests;
