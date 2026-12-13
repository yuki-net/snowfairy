//! Extension API v2。1 行 1 JSON-RPC 2.0 over stdio。
//!
//! v1（crate 直下の Native C ABI と `wit/v1`）とは独立した版で、同じ package が
//! 両方を宣言できる。
//!
//! 契約（封筒・lifecycle・method・OpenRPC・`sf.target.*`・`sf.ui.*`・`PanelUi`）の
//! 正本は公開リポジトリ `yuki-net/sf-ext-sdk`（#665）。本体はタグ固定で取り込んで
//! ここから再エクスポートする。契約を変えるときは SDK を先に変えてタグを上げる。

pub use sf_ext_sdk::*;
