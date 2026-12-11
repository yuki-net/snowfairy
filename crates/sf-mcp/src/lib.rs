//! MCP サーバー・ツール登録の共通ハブ。
//!
//! 外部拡張は [`McpProvider`] を実装し、[`McpRegistry::register_provider`] で
//! サーバーとツールを登録する。接続のライフサイクル・プロセス管理・ルーティングは
//! `sf-host` が持ち、この crate は「誰がどのサーバーとツールを提供するか」だけを
//! 検証して保持する。UI へ依存しない。

use std::collections::BTreeMap;
use std::fmt;

/// 拡張が提供する MCP ツール 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    /// ツール引数の JSON Schema。
    pub input_schema: serde_json::Value,
}

impl McpTool {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        input_schema: serde_json::Value,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema,
        }
    }
}

/// 拡張が提供する MCP サーバー 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServer {
    /// 拡張名前空間を含む一意な ID。
    pub id: String,
    pub name: String,
    pub tools: Vec<McpTool>,
}

impl McpServer {
    pub fn new(id: impl Into<String>, name: impl Into<String>, tools: Vec<McpTool>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tools,
        }
    }

    fn validate(&self) -> Result<(), McpError> {
        validate_name(&self.id, NameKind::Server)?;
        let mut names = std::collections::BTreeSet::new();
        for tool in &self.tools {
            validate_name(&tool.name, NameKind::Tool)?;
            if !names.insert(tool.name.as_str()) {
                return Err(McpError::DuplicateTool {
                    server: self.id.clone(),
                    tool: tool.name.clone(),
                });
            }
        }
        Ok(())
    }
}

/// 外部拡張が実装する登録フック。拡張側の登録処理をこの境界に閉じ込める。
pub trait McpProvider: Send + Sync {
    fn server(&self) -> Result<McpServer, McpError>;
}

/// 登録の失敗。呼び出し側は拡張の不備として扱い、他の拡張の登録を止めない。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpError {
    InvalidServerId(String),
    InvalidToolName(String),
    DuplicateServer(String),
    DuplicateTool { server: String, tool: String },
}

impl fmt::Display for McpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidServerId(id) => write!(formatter, "MCP サーバー ID が不正: {id}"),
            Self::InvalidToolName(name) => write!(formatter, "MCP ツール名が不正: {name}"),
            Self::DuplicateServer(id) => write!(formatter, "MCP サーバーが重複: {id}"),
            Self::DuplicateTool { server, tool } => {
                write!(formatter, "MCP ツールが重複: {server}/{tool}")
            }
        }
    }
}

impl std::error::Error for McpError {}

/// 登録済みの MCP サーバーとツール。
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
        self.servers.insert(server.id.clone(), server);
        Ok(())
    }

    pub fn register_provider(&mut self, provider: &dyn McpProvider) -> Result<(), McpError> {
        self.register(provider.server()?)
    }

    pub fn server(&self, id: &str) -> Option<&McpServer> {
        self.servers.get(id)
    }

    pub fn servers(&self) -> impl Iterator<Item = &McpServer> {
        self.servers.values()
    }

    pub fn tools(&self) -> impl Iterator<Item = (&McpServer, &McpTool)> {
        self.servers
            .values()
            .flat_map(|server| server.tools.iter().map(move |tool| (server, tool)))
    }

    pub fn is_empty(&self) -> bool {
        self.servers.is_empty()
    }
}

enum NameKind {
    Server,
    Tool,
}

fn validate_name(name: &str, kind: NameKind) -> Result<(), McpError> {
    let invalid = name.is_empty() || name.chars().any(|character| character.is_whitespace());
    if !invalid {
        return Ok(());
    }
    Err(match kind {
        NameKind::Server => McpError::InvalidServerId(name.to_string()),
        NameKind::Tool => McpError::InvalidToolName(name.to_string()),
    })
}

#[cfg(test)]
mod tests;
