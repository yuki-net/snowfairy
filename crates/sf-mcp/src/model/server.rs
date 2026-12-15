//! サーバーの提供元と登録表の 1 列。

use super::endpoint::validate_endpoint;
use super::{MAX_PUBLIC_NAME, McpEndpoint, McpError, McpTool};

const SEPARATOR: &str = "__";
/// 本体機能のサーバー ID。
pub const CORE_SERVER_ID: &str = "core";
/// 指すだけの枠のサーバー ID の接頭辞。
pub const ENDPOINT_PREFIX: &str = "user.";

/// サーバーの提供元。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpSource {
    /// 本体機能。ID は `core`。
    Builtin,
    /// v2 拡張が `mcp` を宣言したメソッド。ID は拡張 ID と同じ。
    Extension { extension_id: String },
    /// 既存の MCP サーバーを指すだけの枠。ID は `user.<名前>`。
    Endpoint(McpEndpoint),
}

/// 登録表の 1 列。
#[derive(Clone, Debug, PartialEq)]
pub struct McpServer {
    pub id: String,
    pub title: String,
    pub enabled: bool,
    pub source: McpSource,
    pub tools: Vec<McpTool>,
}

impl McpServer {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        source: McpSource,
        tools: Vec<McpTool>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            enabled: true,
            source,
            tools,
        }
    }

    /// 指すだけの枠は利用者が明示的に有効にするまで無効にする。
    pub fn endpoint(
        name: &str,
        title: impl Into<String>,
        endpoint: McpEndpoint,
        tools: Vec<McpTool>,
    ) -> Self {
        let mut server = Self::new(
            format!("{ENDPOINT_PREFIX}{name}"),
            title,
            McpSource::Endpoint(endpoint),
            tools,
        );
        server.enabled = false;
        server
    }

    pub fn validate(&self) -> Result<(), McpError> {
        let invalid = || McpError::InvalidServerId(self.id.clone());
        match &self.source {
            McpSource::Builtin => {
                if self.id != CORE_SERVER_ID {
                    return Err(invalid());
                }
            }
            McpSource::Extension { extension_id } => {
                if &self.id != extension_id
                    || !valid_local_id(&self.id)
                    || self.id == CORE_SERVER_ID
                    || self.id == "sf"
                    || self.id.starts_with("sf.")
                    || self.id.starts_with(ENDPOINT_PREFIX)
                {
                    return Err(invalid());
                }
            }
            McpSource::Endpoint(endpoint) => {
                let name = self.id.strip_prefix(ENDPOINT_PREFIX).ok_or_else(invalid)?;
                if !valid_local_id(name) {
                    return Err(invalid());
                }
                validate_endpoint(&self.id, endpoint)?;
                if self.enabled {
                    return Err(McpError::EndpointStartsEnabled(self.id.clone()));
                }
            }
        }
        validate_tools(&self.id, &self.tools)
    }
}

fn valid_local_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.ends_with('.')
        && !id.contains("..")
        && id
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
}

pub fn validate_tools(server: &str, tools: &[McpTool]) -> Result<(), McpError> {
    let mut names = std::collections::BTreeSet::new();
    for tool in tools {
        let valid = !tool.name.is_empty()
            && tool.name.len() <= 128
            && tool
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        if !valid {
            return Err(McpError::InvalidToolName(tool.name.clone()));
        }
        if tool.annotations.read_only && tool.annotations.destructive {
            return Err(McpError::ConflictingAnnotations {
                server: server.to_string(),
                tool: tool.name.clone(),
            });
        }
        if !names.insert(tool.name.as_str()) {
            return Err(McpError::DuplicateTool {
                server: server.to_string(),
                tool: tool.name.clone(),
            });
        }
        public_name(server, &tool.name)?;
    }
    Ok(())
}

/// クライアントへ見せる名前。`[A-Za-z0-9_-]` 以外は `_` へ写し、`<server>__<tool>` にする。
pub fn public_name(server: &str, tool: &str) -> Result<String, McpError> {
    let map = |text: &str| -> String {
        text.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let name = format!("{}{SEPARATOR}{}", map(server), map(tool));
    if name.len() > MAX_PUBLIC_NAME {
        return Err(McpError::PublicNameTooLong(name));
    }
    Ok(name)
}
