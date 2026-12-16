//! Desktop と Web が共有する画面の組み立て。
//!
//! 画面は `view`、起動時に一度だけ行う初期化は `wiring` が持つ。起動 entry と
//! Composition Root は `sf-app-desktop` と `sf-app-web-wasm` が持つ。

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

mod view;
mod wiring;

#[cfg(target_family = "wasm")]
pub use view::web_fonts;
pub use view::{
    ConnectionIdentity, DesktopServices, InitialView, UpdaterHandle, WorkspaceOption,
    application_assets, boot, keymap, registry, web_bridge,
};
#[cfg(not(target_family = "wasm"))]
pub use view::{desktop_application, on_last_window_closed, open_desktop_window};
#[cfg(not(target_family = "wasm"))]
pub use wiring::startup::{init_tracing, initialize};
