//! DesktopとWebで共通に使う非同期要求の順序と接続寿命。

mod model;
mod service;
pub mod state;

#[cfg(target_arch = "wasm32")]
pub use model::browser_endpoint;
pub use model::web_capabilities;
pub use service::{panels, targets, workbench};
pub use state as client_state;
