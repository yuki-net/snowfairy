//! Host への接続の実装。

#[cfg(not(target_arch = "wasm32"))]
pub mod connection;
