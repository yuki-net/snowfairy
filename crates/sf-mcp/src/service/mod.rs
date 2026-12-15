//! 登録表。サーバーを登録・有効化し、公開名からツールを引く。

use std::collections::BTreeMap;

use crate::model::{McpError, McpServer, McpTool, public_name, validate_tools};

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
