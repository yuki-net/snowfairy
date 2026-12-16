//! ブラウザー向けの Web entry。
//!
//! 通信・回帰検証用の `WebSession` と、本番の UI を起動する wasm entry を持つ。

mod adapter;
mod wiring;
#[cfg(target_arch = "wasm32")]
extern crate gpui_preview as gpui;

#[cfg(target_arch = "wasm32")]
pub use adapter::connection;
#[cfg(target_arch = "wasm32")]
pub use adapter::session::WebSession;
#[cfg(target_arch = "wasm32")]
pub use wiring::entry::{connection_info, is_ready, start};
