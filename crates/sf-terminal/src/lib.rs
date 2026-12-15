//! Terminal feature: session state shared with the Host and the GPUI view.
//!
//! `service` は PTY bytes を画面へ反映する描画エンジン、`adapter` は Host 側の PTY
//! セッション、`state` は Host と同期する Session、`view` は GPUI の表示と表示用の状態を
//! 持つ。`adapter` は feature `host`、`state` / `view` は feature `app` で有効になる。

#[cfg(all(target_family = "wasm", feature = "app"))]
extern crate gpui_preview as gpui;

pub mod model;
pub mod service;
#[cfg(feature = "host")]
pub mod adapter;
#[cfg(feature = "app")]
pub mod state;
#[cfg(feature = "app")]
pub mod view;

#[cfg(feature = "app")]
pub use view::{TerminalFeature, TerminalFeatureEvent};
