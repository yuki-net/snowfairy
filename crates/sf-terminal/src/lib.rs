//! Terminal feature: session state shared with the Host and the GPUI view.
//!
//! `model` は純粋なデータ型、`state` は Host と同期する Session、`view` は GPUI の
//! 表示と表示用の状態を持つ。Feature の宣言は `view` が持つ。

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

pub mod model;
pub mod state;
pub mod view;

pub use view::{TerminalFeature, TerminalFeatureEvent};
