//! Files / Resource Manager features: process state. 画面の Entity は `sf-app-workbench`。
//!
//! `model` は機能が扱う純粋なデータ型と宣言、`state` は Host と同期する process の Session。

pub mod model;
pub mod state;

pub(crate) use sf_app_core::ids as id;

pub use model::{RESOURCES_PANEL_ID, files_descriptor, resource_descriptor};
pub use state::ProcessSession;
