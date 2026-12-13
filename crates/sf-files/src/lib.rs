//! Files / Resource Manager features: process state and the GPUI views.
//!
//! `model` は機能が扱う純粋なデータ型、`state` は Host と同期する process の
//! Session、`view` はファイルツリーとリソース管理の表示を持つ。

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

pub mod model;
pub mod state;
pub mod view;

pub(crate) use sf_app_shell::commands;
pub(crate) use sf_app_shell::ids as id;
pub(crate) use sf_app_shell::runtime::client_adapter;
pub(crate) use sf_ui_kit::components;
pub(crate) use sf_ui_kit::timer;

pub use state::ProcessSession;
pub use view::{files_descriptor, resource_descriptor};
