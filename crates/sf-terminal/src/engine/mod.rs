//! Host と Client が共有する Terminal の画面モデル。
//!
//! Host は PTY 出力を [`TerminalEngine`] で差分へ変換し、Client は
//! [`portable::Renderer`] を wasm でも利用できる。どちらも PTY や Host の
//! セッションを所有せず、`sf_protocol::terminal` の値だけを組み立てる。

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{TerminalEngine, normalized_size};

pub mod portable;
