//! DesktopとWebで共通に使う非同期要求の順序と接続寿命。

pub mod client_state;
pub mod panels;
pub mod targets;
pub mod web_capabilities;
pub mod workbench;

#[cfg(target_arch = "wasm32")]
pub mod browser;
#[cfg(target_arch = "wasm32")]
pub mod browser_endpoint;
