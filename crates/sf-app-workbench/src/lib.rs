//! Desktop と Web が共有する画面の組み立て。
//!
//! UI は `ui` module が持ち、起動 entry と Composition Root は `sf-app-desktop` と
//! `sf-app-web-wasm` が持つ。

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

pub mod ui;
