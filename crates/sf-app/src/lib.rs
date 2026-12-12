//! Desktop の組み立てに共有する接続・アップデータ。
//!
//! UI は `ui` module が持ち、この crate の binary が Composition Root として組み立てる。

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

pub mod ui;
