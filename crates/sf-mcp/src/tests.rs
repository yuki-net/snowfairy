use super::*;

fn tool(name: &str) -> McpTool {
    McpTool::new(name, "説明", serde_json::json!({ "type": "object" }))
}

fn server(id: &str) -> McpServer {
    McpServer::new(id, "サーバー", vec![tool("read")])
}

#[test]
fn registers_servers_and_lists_tools() {
    let mut registry = McpRegistry::new();
    registry.register(server("snowfairy.git")).unwrap();
    assert_eq!(registry.servers().count(), 1);
    assert_eq!(registry.server("snowfairy.git").unwrap().tools.len(), 1);
    let tools = registry
        .tools()
        .map(|(server, tool)| format!("{}/{}", server.id, tool.name))
        .collect::<Vec<_>>();
    assert_eq!(tools, vec!["snowfairy.git/read"]);
}

#[test]
fn rejects_duplicate_servers_and_tools() {
    let mut registry = McpRegistry::new();
    registry.register(server("snowfairy.git")).unwrap();
    assert_eq!(
        registry.register(server("snowfairy.git")),
        Err(McpError::DuplicateServer("snowfairy.git".into()))
    );
    let duplicate_tool = McpServer::new(
        "snowfairy.git",
        "サーバー",
        vec![tool("read"), tool("read")],
    );
    assert!(matches!(
        registry.register(duplicate_tool),
        Err(McpError::DuplicateTool { .. })
    ));
}

#[test]
fn rejects_names_with_whitespace_or_empty() {
    let mut registry = McpRegistry::new();
    assert_eq!(
        registry.register(server("")),
        Err(McpError::InvalidServerId(String::new()))
    );
    assert!(matches!(
        registry.register(McpServer::new("snowfairy git", "サーバー", vec![])),
        Err(McpError::InvalidServerId(_))
    ));
    assert!(matches!(
        registry.register(McpServer::new(
            "snowfairy.git",
            "サーバー",
            vec![tool("read file")]
        )),
        Err(McpError::InvalidToolName(_))
    ));
}

struct ExampleProvider;

impl McpProvider for ExampleProvider {
    fn server(&self) -> Result<McpServer, McpError> {
        Ok(server("snowfairy.example"))
    }
}

#[test]
fn provider_hook_registers_through_the_trait() {
    let mut registry = McpRegistry::new();
    registry.register_provider(&ExampleProvider).unwrap();
    assert!(registry.server("snowfairy.example").is_some());
    assert!(!registry.is_empty());
}
