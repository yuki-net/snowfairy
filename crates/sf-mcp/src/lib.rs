//! Host の MCP 登録表。
//!
//! 本体機能・v2 拡張が明示したメソッド・既存の MCP サーバーを指すだけの枠を、
//! 1 つの表に同じ列として並べる。ここは「どのサーバーがどのツールを持つか」の
//! データと検証だけを持ち、接続・プロセス管理・中継は `sf-host` が行う。
//! 契約は `docs/specs/mcp.md`。

use std::collections::BTreeMap;

mod endpoint;
mod error;
mod tool;

pub use endpoint::{McpCredentialRef, McpEndpoint, McpEnvRef};
pub use error::McpError;
pub use tool::{McpTool, McpToolAnnotations};

use endpoint::validate_endpoint;

/// 公開名（`<server>__<tool>`）の最大文字数。
pub const MAX_PUBLIC_NAME: usize = 64;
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

    fn validate(&self) -> Result<(), McpError> {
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

fn validate_tools(server: &str, tools: &[McpTool]) -> Result<(), McpError> {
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

/// 登録済みのサーバーとツール。
#[derive(Debug, Default)]
pub struct McpRegistry {
    servers: BTreeMap<String, McpServer>,
}

impl McpRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, server: McpServer) -> Result<(), McpError> {
        server.validate()?;
        if self.servers.contains_key(&server.id) {
            return Err(McpError::DuplicateServer(server.id));
        }
        self.check_collisions(&server)?;
        self.servers.insert(server.id.clone(), server);
        Ok(())
    }

    /// 取り除く。無効化ではなく登録そのものを消す。
    pub fn remove(&mut self, id: &str) -> Option<McpServer> {
        self.servers.remove(id)
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), McpError> {
        self.servers
            .get_mut(id)
            .map(|server| server.enabled = enabled)
            .ok_or_else(|| McpError::UnknownServer(id.to_string()))
    }

    /// ツール一覧を差し替える（指すだけの枠が接続後に取得する場合など）。
    /// 失敗したときは元のツールを残す。
    pub fn replace_tools(&mut self, id: &str, tools: Vec<McpTool>) -> Result<(), McpError> {
        let current = self
            .servers
            .get(id)
            .ok_or_else(|| McpError::UnknownServer(id.to_string()))?;
        let mut candidate = current.clone();
        candidate.tools = tools;
        validate_tools(id, &candidate.tools)?;
        let others = self.servers.values().filter(|server| server.id != id);
        check_against(others, &candidate)?;
        self.servers.insert(id.to_string(), candidate);
        Ok(())
    }

    fn check_collisions(&self, server: &McpServer) -> Result<(), McpError> {
        check_against(self.servers.values(), server)
    }

    pub fn server(&self, id: &str) -> Option<&McpServer> {
        self.servers.get(id)
    }

    pub fn servers(&self) -> impl Iterator<Item = &McpServer> {
        self.servers.values()
    }

    /// 有効なサーバーのツールを公開名つきで返す。
    pub fn tools(&self) -> impl Iterator<Item = (String, &McpServer, &McpTool)> {
        self.servers
            .values()
            .filter(|server| server.enabled)
            .flat_map(|server| {
                server.tools.iter().map(move |tool| {
                    let name =
                        public_name(&server.id, &tool.name).expect("登録時に公開名を検証済み");
                    (name, server, tool)
                })
            })
    }

    /// 公開名から有効なツールを引く。無効なサーバーのツールは見つからない。
    pub fn resolve(&self, public: &str) -> Option<(&McpServer, &McpTool)> {
        self.tools()
            .find(|(name, _, _)| name == public)
            .map(|(_, server, tool)| (server, tool))
    }

    pub fn is_empty(&self) -> bool {
        self.servers.is_empty()
    }
}

/// 公開名の衝突は有効・無効にかかわらず拒否する（有効化で突然衝突しない）。
fn check_against<'a>(
    others: impl Iterator<Item = &'a McpServer>,
    server: &McpServer,
) -> Result<(), McpError> {
    let mut taken = BTreeMap::new();
    for other in others {
        for tool in &other.tools {
            if let Ok(name) = public_name(&other.id, &tool.name) {
                taken.insert(name, ());
            }
        }
    }
    for tool in &server.tools {
        let name = public_name(&server.id, &tool.name)?;
        if taken.insert(name.clone(), ()).is_some() {
            return Err(McpError::PublicNameCollision {
                public: name,
                server: server.id.clone(),
                tool: tool.name.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
