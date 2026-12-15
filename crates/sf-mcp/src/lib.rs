//! Host の MCP 登録表。
//!
//! 本体機能・v2 拡張が明示したメソッド・既存の MCP サーバーを指すだけの枠を、
//! 1 つの表に同じ列として並べる。`model` が値と規則、`service` が登録表を持ち、
//! 接続・プロセス管理・中継は `sf-host` が行う。契約は `docs/specs/mcp.md`。

pub mod model;
pub mod service;

pub use model::{
    CORE_SERVER_ID, ENDPOINT_PREFIX, MAX_PUBLIC_NAME, McpCredentialRef, McpEndpoint, McpEnvRef,
    McpError, McpServer, McpSource, McpTool, McpToolAnnotations, public_name,
};
pub use service::McpRegistry;

#[cfg(test)]
mod tests;
