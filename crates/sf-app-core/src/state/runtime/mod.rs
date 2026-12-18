//! GPUI に依存しない Client 側の処理 runtime。Client の状態を worker で直列化する。

pub mod client_worker;
#[cfg(not(target_family = "wasm"))]
pub mod extension_loading;
pub mod snapshot;
