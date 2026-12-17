//! Terminal feature: Host と同期する Session 状態と描画エンジン。GPUI は持たない。
//!
//! `service` は PTY bytes を画面へ反映する描画エンジン、`adapter` は Host 側の PTY
//! セッション、`state` は Host と同期する Session。`adapter` は feature `host` で有効になる。

#[cfg(feature = "host")]
pub mod adapter;
pub mod model;
pub mod service;
pub mod state;
