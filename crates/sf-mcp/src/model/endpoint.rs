//! 指すだけの枠の接続先。

use super::McpError;

/// 秘密値そのものではなく、credential 保存への参照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpCredentialRef(pub String);

/// 子プロセスの環境変数。値は credential 参照で持つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpEnvRef {
    pub name: String,
    pub credential: McpCredentialRef,
}

/// 指すだけの枠の接続先。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpEndpoint {
    Stdio {
        command: String,
        args: Vec<String>,
        cwd: Option<String>,
        env: Vec<McpEnvRef>,
    },
    Http {
        url: String,
        auth: Option<McpCredentialRef>,
    },
}

pub(crate) fn validate_endpoint(server: &str, endpoint: &McpEndpoint) -> Result<(), McpError> {
    let invalid = |reason: &'static str| McpError::InvalidEndpoint {
        server: server.to_string(),
        reason,
    };
    match endpoint {
        McpEndpoint::Stdio { command, env, .. } => {
            if command.trim().is_empty() || command.contains('\0') {
                return Err(invalid("command が空、または不正"));
            }
            for entry in env {
                let mut chars = entry.name.chars();
                let head_ok = chars
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
                if !head_ok || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(invalid("環境変数名が不正"));
                }
            }
        }
        McpEndpoint::Http { url, .. } => {
            if !(url.starts_with("https://") || url.starts_with("http://"))
                || url.chars().any(char::is_whitespace)
            {
                return Err(invalid("url は http(s) の空白なし文字列"));
            }
        }
    }
    Ok(())
}
