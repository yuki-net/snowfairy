//! Editor 機能の純粋な型（描画・I/O に依存しない）。

mod descriptor;
pub mod syntax;

pub use descriptor::{descriptor, rust_descriptor};
