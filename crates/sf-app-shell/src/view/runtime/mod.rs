//! Client 側の処理 runtime の GPUI への橋渡し。
//!
//! worker の本体（GPUI 非依存）は `state::runtime`。ここは GPUI の Context へつなぐ部分と、
//! 設定の購読を持つ。`sf-app-workbench` の UI は従来のパスのままこの module を使う。

pub mod client_adapter;
pub mod settings_coordinator;
pub mod settings_sources;

pub use sf_app_core::state::runtime::client_worker;
#[cfg(not(target_family = "wasm"))]
pub use sf_app_core::state::runtime::extension_loading;
