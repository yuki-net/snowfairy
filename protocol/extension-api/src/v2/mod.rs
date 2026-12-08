//! Extension API v2。1 行 1 JSON-RPC 2.0 over stdio。
//!
//! v1（crate 直下の Native C ABI と `wit/v1`）とは独立した版で、同じ package が
//! 両方を宣言できる。拡張プロセスは stdin/stdout を JSON-RPC 2.0 のメッセージ列として
//! 使い、[`lifecycle`] の `sf.lifecycle.init` でプロトコル版を交渉してから Capability
//! ごとの版を宣言する。
//!
//! 名前空間は 2 つだけ。`sf.*` は本体が定義する標準契約、`<拡張ID>.*` は拡張自身が
//! 生やす独自メソッドである。予約プレフィックス `sf.` を拡張側が使うことは
//! [`method::MethodScope`] の検証で拒否する。

pub mod jsonrpc;
pub mod lifecycle;
pub mod method;
pub mod openrpc;
pub mod target;
pub mod ui;

/// Extension API v2 のプロトコル版。`sf.lifecycle.init` で交換する。
pub const PROTOCOL_VERSION: &str = "2.0";

/// 本体が予約する名前空間のプレフィックス。この下は本体だけが定義する。
pub const HOST_NAMESPACE: &str = "sf";

/// 本体が予約する名前空間の区切りまで含めた形。
pub const HOST_NAMESPACE_PREFIX: &str = "sf.";

pub use jsonrpc::{
    INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, JSONRPC_VERSION, MAX_LINE_BYTES,
    METHOD_NOT_FOUND, PARSE_ERROR, RpcError, RpcId, RpcMessage, RpcNotification, RpcRequest,
    RpcResponse,
};
pub use lifecycle::{
    CapabilityVersions, INIT_METHOD, LifecycleInitParams, LifecycleInitResult, SHUTDOWN_METHOD,
};
pub use method::{
    InvalidMethodName, MethodCatalog, MethodEffect, MethodScope, MethodSpec, NotificationSpec,
};
