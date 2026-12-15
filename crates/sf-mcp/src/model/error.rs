//! 登録の失敗。

use std::fmt;

use super::MAX_PUBLIC_NAME;

/// 登録の失敗。呼び出し側は 1 件の不備として扱い、他の登録を止めない。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpError {
    InvalidServerId(String),
    InvalidToolName(String),
    InvalidEndpoint {
        server: String,
        reason: &'static str,
    },
    DuplicateServer(String),
    DuplicateTool {
        server: String,
        tool: String,
    },
    ConflictingAnnotations {
        server: String,
        tool: String,
    },
    PublicNameTooLong(String),
    PublicNameCollision {
        public: String,
        server: String,
        tool: String,
    },
    UnknownServer(String),
    EndpointStartsEnabled(String),
}

impl fmt::Display for McpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidServerId(id) => write!(formatter, "MCP サーバー ID が不正: {id}"),
            Self::InvalidToolName(name) => write!(formatter, "MCP ツール名が不正: {name}"),
            Self::InvalidEndpoint { server, reason } => {
                write!(formatter, "MCP 接続先が不正: {server}（{reason}）")
            }
            Self::DuplicateServer(id) => write!(formatter, "MCP サーバーが重複: {id}"),
            Self::DuplicateTool { server, tool } => {
                write!(formatter, "MCP ツールが重複: {server}/{tool}")
            }
            Self::ConflictingAnnotations { server, tool } => {
                write!(formatter, "MCP ツールの注釈が矛盾: {server}/{tool}")
            }
            Self::PublicNameTooLong(name) => {
                write!(
                    formatter,
                    "MCP 公開名が {MAX_PUBLIC_NAME} 文字を超過: {name}"
                )
            }
            Self::PublicNameCollision {
                public,
                server,
                tool,
            } => write!(formatter, "MCP 公開名が衝突: {public}（{server}/{tool}）"),
            Self::UnknownServer(id) => write!(formatter, "MCP サーバーが未登録: {id}"),
            Self::EndpointStartsEnabled(id) => write!(
                formatter,
                "MCP の指すだけの枠は無効で登録する: {id}（登録後に set_enabled で有効にする）"
            ),
        }
    }
}

impl std::error::Error for McpError {}
