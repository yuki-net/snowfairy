//! 契約クレート（`sf-protocol`, `sf-extension-api`）から上位クレートへの依存禁止。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "protocol_no_upstream";

const SCOPED_DIRECTORIES: &[&str] = &["crates/sf-protocol", "crates/sf-extension-api"];

const FORBIDDEN: &[&str] = &[
    "sf-host",
    "sf-client",
    "sf-mcp",
    "sf-workspace",
    "sf-app",
    "sf-ui-kit",
    "sf-editor",
    "sf-terminal",
    "sf-files",
    "gpui",
];

pub struct ProtocolNoUpstream;

pub static RULE: ProtocolNoUpstream = ProtocolNoUpstream;

impl Rule for ProtocolNoUpstream {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for krate in context.workspace.crates() {
            if !SCOPED_DIRECTORIES.contains(&krate.directory.as_str()) {
                continue;
            }
            for dependency in &krate.dependencies {
                if !FORBIDDEN.contains(&dependency.name.as_str()) {
                    continue;
                }
                if context.checkable(ID, &krate.manifest_path) {
                    diagnostics.push(Diagnostic::new(
                        ID,
                        &krate.manifest_path,
                        dependency.line,
                        1,
                        format!(
                            "契約クレート `{}` が上位クレート `{}` に依存している",
                            krate.name, dependency.name
                        ),
                        "契約は最下層に置く。共有する型は `sf-protocol` へ、UI 部品は `sf-ui-kit` へ移す",
                    ));
                }
            }
        }
        diagnostics
    }
}
