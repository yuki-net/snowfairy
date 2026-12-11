//! `super` を 2 段以上たどる import の禁止。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "common_no_deep_super";

pub struct NoDeepSuper;

pub static RULE: NoDeepSuper = NoDeepSuper;

impl Rule for NoDeepSuper {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.files() {
            if !context.checkable(ID, file.relative()) {
                continue;
            }
            let Some(syntax) = context.syntax(file) else {
                continue;
            };
            let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
                parts
                    .windows(2)
                    .any(|pair| pair[0].0 == "super" && pair[1].0 == "super")
            });
            matcher.scan(syntax);
            for (path, line, column) in util::unique_lines(matcher.hits) {
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    line,
                    column,
                    format!("`super` を 2 段以上たどっている（`{path}::…`）"),
                    "`crate::` からの絶対 path にするか、公開 API を 1 段上に置き直す",
                ));
            }
        }
        diagnostics
    }
}
