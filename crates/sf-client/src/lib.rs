//! DesktopとWebで共通に使う非同期要求の順序と接続寿命。

mod adapter;
mod model;
mod port;
mod service;

#[cfg(target_arch = "wasm32")]
pub use adapter::browser;
#[cfg(not(target_arch = "wasm32"))]
pub use adapter::connection;
pub use model::ClientError;
pub use port::AsyncHostConnection;
pub use service::ClientCore;
