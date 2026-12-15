//! 値と規則。登録表の中身（サーバー・ツール・接続先・失敗）と公開名の作り方。

mod endpoint;
mod error;
mod server;
mod tool;

pub use endpoint::{McpCredentialRef, McpEndpoint, McpEnvRef};
pub use error::McpError;
pub use server::{
    CORE_SERVER_ID, ENDPOINT_PREFIX, McpServer, McpSource, public_name, validate_tools,
};
pub use tool::{McpTool, McpToolAnnotations};

/// 公開名（`<server>__<tool>`）の最大文字数。
pub const MAX_PUBLIC_NAME: usize = 64;
