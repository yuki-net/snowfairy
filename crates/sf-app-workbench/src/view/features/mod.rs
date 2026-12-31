//! 本体が持つ Feature のうち、機能 crate へ分けないもの。

pub(crate) mod command_search;
pub(crate) mod conversation;
pub(crate) mod editor;
pub(crate) mod extensions_fixtures;
pub(crate) mod file_tree;
pub(crate) mod keymap;
pub(crate) mod quota;
pub(crate) mod resource_manager;
pub(crate) mod settings;
pub(crate) mod terminal;
pub(crate) use sf_app_shell::runtime::{settings_coordinator, settings_sources};
pub(crate) mod update;
pub(crate) mod v2_panels;

pub mod id {
    pub use sf_app_shell::ids::*;
}
