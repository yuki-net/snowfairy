//! MCP ツールの型。

/// ツールの注釈。MCP ではヒントにすぎないため、強制は Host が行う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpToolAnnotations {
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub open_world: bool,
}

impl McpToolAnnotations {
    pub const fn read() -> Self {
        Self {
            read_only: true,
            destructive: false,
            idempotent: true,
            open_world: false,
        }
    }

    pub const fn write() -> Self {
        Self {
            read_only: false,
            destructive: false,
            idempotent: false,
            open_world: false,
        }
    }

    pub const fn destructive() -> Self {
        Self {
            read_only: false,
            destructive: true,
            idempotent: false,
            open_world: false,
        }
    }

    /// 外部（登録表の外）へ繋がるツール。結果に外部の指示が混ざり得る。
    pub const fn with_open_world(mut self) -> Self {
        self.open_world = true;
        self
    }
}

/// MCP ツール 1 つ。`name` はサーバー内の名前で、公開名は登録表が作る。
#[derive(Clone, Debug, PartialEq)]
pub struct McpTool {
    pub name: String,
    pub title: Option<String>,
    pub description: String,
    pub input_schema: serde_json::Value,
    pub output_schema: Option<serde_json::Value>,
    pub annotations: McpToolAnnotations,
}

impl McpTool {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        input_schema: serde_json::Value,
        annotations: McpToolAnnotations,
    ) -> Self {
        Self {
            name: name.into(),
            title: None,
            description: description.into(),
            input_schema,
            output_schema: None,
            annotations,
        }
    }
}
