use super::*;

fn tool(name: &str) -> McpTool {
    McpTool::new(
        name,
        "説明",
        serde_json::json!({ "type": "object" }),
        McpToolAnnotations::read(),
    )
}

fn extension(id: &str, tools: &[&str]) -> McpServer {
    McpServer::new(
        id,
        "拡張",
        McpSource::Extension {
            extension_id: id.into(),
        },
        tools.iter().map(|name| tool(name)).collect(),
    )
}

fn stdio() -> McpEndpoint {
    McpEndpoint::Stdio {
        command: "npx".into(),
        args: vec!["server".into()],
        cwd: None,
        env: vec![],
    }
}

#[test]
fn lists_builtin_extension_and_endpoint_in_one_table() {
    let mut registry = McpRegistry::new();
    registry
        .register(McpServer::new(
            "core",
            "本体",
            McpSource::Builtin,
            vec![tool("workspace")],
        ))
        .unwrap();
    registry
        .register(extension("snowfairy.git", &["git.status"]))
        .unwrap();
    let remote = McpServer::endpoint("memo", "メモ", stdio(), vec![tool("Search")]);
    registry.register(remote).unwrap();
    registry.set_enabled("user.memo", true).unwrap();
    let names = registry
        .tools()
        .map(|(name, _, _)| name)
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        vec![
            "core__workspace",
            "snowfairy_git__git_status",
            "user_memo__Search"
        ]
    );
}

#[test]
fn endpoint_is_disabled_until_enabled() {
    let mut registry = McpRegistry::new();
    registry
        .register(McpServer::endpoint(
            "memo",
            "メモ",
            stdio(),
            vec![tool("read")],
        ))
        .unwrap();
    assert!(registry.resolve("user_memo__read").is_none());
    registry.set_enabled("user.memo", true).unwrap();
    assert!(registry.resolve("user_memo__read").is_some());
    assert_eq!(
        registry.set_enabled("user.none", true),
        Err(McpError::UnknownServer("user.none".into()))
    );
}

#[test]
fn server_ids_follow_their_source() {
    let mut registry = McpRegistry::new();
    let bad_core = McpServer::new("other", "x", McpSource::Builtin, vec![]);
    assert!(matches!(
        registry.register(bad_core),
        Err(McpError::InvalidServerId(_))
    ));
    for id in ["core", "sf", "sf.x", "user.x", "Bad", "a..b", ""] {
        assert!(
            matches!(
                registry.register(extension(id, &[])),
                Err(McpError::InvalidServerId(_))
            ),
            "{id}"
        );
    }
    let mismatch = McpServer::new(
        "a.b",
        "x",
        McpSource::Extension {
            extension_id: "c.d".into(),
        },
        vec![],
    );
    assert!(matches!(
        registry.register(mismatch),
        Err(McpError::InvalidServerId(_))
    ));
    let no_prefix = McpServer::new("memo", "x", McpSource::Endpoint(stdio()), vec![]);
    assert!(matches!(
        registry.register(no_prefix),
        Err(McpError::InvalidServerId(_))
    ));
}

#[test]
fn rejects_duplicates_and_public_name_collisions() {
    let mut registry = McpRegistry::new();
    registry.register(extension("a.b", &["x"])).unwrap();
    assert_eq!(
        registry.register(extension("a.b", &[])),
        Err(McpError::DuplicateServer("a.b".into()))
    );
    assert_eq!(
        registry.register(extension("a.c", &["x", "x"])),
        Err(McpError::DuplicateTool {
            server: "a.c".into(),
            tool: "x".into()
        })
    );
    // `a.b` と `a_b` は同じ公開名 `a_b__x` へ写る。
    assert!(matches!(
        registry.register(extension("a_b", &["x"])),
        Err(McpError::PublicNameCollision { .. })
    ));
    // 衝突しなかった登録は残る。
    assert_eq!(registry.servers().count(), 1);
}

#[test]
fn public_names_are_client_safe_and_bounded() {
    assert_eq!(public_name("a.b", "run.fast").unwrap(), "a_b__run_fast");
    let long = "x".repeat(MAX_PUBLIC_NAME);
    assert!(matches!(
        public_name("a", &long),
        Err(McpError::PublicNameTooLong(_))
    ));
    let mut registry = McpRegistry::new();
    assert!(registry.register(extension("a", &[&long])).is_err());
    assert!(matches!(
        registry.register(extension("a", &["bad name"])),
        Err(McpError::InvalidToolName(_))
    ));
}

#[test]
fn validates_endpoints_and_annotations() {
    let mut registry = McpRegistry::new();
    let empty = McpEndpoint::Stdio {
        command: " ".into(),
        args: vec![],
        cwd: None,
        env: vec![],
    };
    assert!(matches!(
        registry.register(McpServer::endpoint("a", "x", empty, vec![])),
        Err(McpError::InvalidEndpoint { .. })
    ));
    let bad_env = McpEndpoint::Stdio {
        command: "x".into(),
        args: vec![],
        cwd: None,
        env: vec![McpEnvRef {
            name: "1BAD".into(),
            credential: McpCredentialRef("c".into()),
        }],
    };
    assert!(matches!(
        registry.register(McpServer::endpoint("b", "x", bad_env, vec![])),
        Err(McpError::InvalidEndpoint { .. })
    ));
    let http = McpEndpoint::Http {
        url: "ftp://x".into(),
        auth: None,
    };
    assert!(matches!(
        registry.register(McpServer::endpoint("c", "x", http, vec![])),
        Err(McpError::InvalidEndpoint { .. })
    ));
    let mut conflicting = tool("t");
    conflicting.annotations.destructive = true;
    assert!(matches!(
        registry.register(McpServer::new(
            "core",
            "x",
            McpSource::Builtin,
            vec![conflicting]
        )),
        Err(McpError::ConflictingAnnotations { .. })
    ));
}

#[test]
fn replace_tools_keeps_previous_tools_on_failure() {
    let mut registry = McpRegistry::new();
    registry.register(extension("a.b", &["x"])).unwrap();
    registry.register(extension("c.d", &["y"])).unwrap();
    assert!(
        registry
            .replace_tools("a.b", vec![tool("t"), tool("t")])
            .is_err()
    );
    assert_eq!(registry.server("a.b").unwrap().tools.len(), 1);
    registry
        .replace_tools("a.b", vec![tool("p"), tool("q")])
        .unwrap();
    assert_eq!(registry.server("a.b").unwrap().tools.len(), 2);
}

#[test]
fn annotations_map_effects() {
    assert!(McpToolAnnotations::read().read_only);
    assert!(McpToolAnnotations::destructive().destructive);
    assert!(!McpToolAnnotations::write().destructive);
    assert!(McpToolAnnotations::read().with_open_world().open_world);
}

#[test]
fn endpoints_must_be_registered_disabled() {
    let mut registry = McpRegistry::new();
    let mut remote = McpServer::endpoint("memo", "メモ", stdio(), vec![]);
    remote.enabled = true;
    assert_eq!(
        registry.register(remote),
        Err(McpError::EndpointStartsEnabled("user.memo".into()))
    );
    assert!(registry.is_empty());
}
