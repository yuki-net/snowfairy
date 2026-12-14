//! Terminal feature: session state shared with the Host and the GPUI view.
//!
//! `engine` は PTY bytes を画面へ反映する描画エンジン、`state` は Host と同期する
//! Session、`view` は GPUI の表示と表示用の状態を持つ。`state` / `view` は feature
//! `app` で有効になる。

#[cfg(all(target_family = "wasm", feature = "app"))]
extern crate gpui_preview as gpui;

pub mod engine;
#[cfg(feature = "host")]
pub mod host;
pub mod model;
#[cfg(feature = "app")]
pub mod state;
#[cfg(feature = "app")]
pub mod view;

#[cfg(feature = "app")]
pub use view::{TerminalFeature, TerminalFeatureEvent};
