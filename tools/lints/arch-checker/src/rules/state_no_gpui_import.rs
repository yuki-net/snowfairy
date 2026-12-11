//! `state` 層から GPUI への依存禁止。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "state_no_gpui_import";

const FORBIDDEN: &[&str] = &["gpui", "gpui_component"];

pub struct StateNoGpuiImport;

pub static RULE: StateNoGpuiImport = StateNoGpuiImport;

impl Rule for StateNoGpuiImport {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.files() {
            let path = file.relative();
            if !util::under(path, "crates")
                || !util::has_directory(path, "state")
                || !context.checkable(ID, path)
            {
                continue;
            }
            let Some(syntax) = context.syntax(file) else {
                continue;
            };
            let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
                FORBIDDEN.contains(&parts[0].0.as_str())
            });
            matcher.scan(syntax);
            for (path, line, column) in util::unique_lines(matcher.hits) {
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    line,
                    column,
                    format!("`state` が GPUI の `{path}` に依存している"),
                    "状態層は純粋な Rust にして単体テスト可能にし、GPUI 型は view 側で変換する",
                ));
            }
        }
        diagnostics
    }
}
