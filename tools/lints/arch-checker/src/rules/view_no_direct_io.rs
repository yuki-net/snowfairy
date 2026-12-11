//! view 層（および UI プリミティブ）からの直接 I/O 禁止。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "view_no_direct_io";

const IO_ROOTS: &[&str] = &[
    "std::fs",
    "std::io",
    "std::net",
    "std::process",
    "tokio::fs",
    "tokio::io",
    "tokio::net",
    "tokio::process",
];

/// `std::*` / `tokio::*` の glob import で持ち込まれる I/O の名前。
const IO_NAMES: &[&str] = &["fs", "io", "net", "process"];

/// UI プリミティブの crate は全体を view とみなす。
const VIEW_CRATES: &[&str] = &["crates/sf-ui-kit"];

pub struct ViewNoDirectIo;

pub static RULE: ViewNoDirectIo = ViewNoDirectIo;

impl Rule for ViewNoDirectIo {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.files() {
            let path = file.relative();
            if !is_view(path) || !context.checkable(ID, path) {
                continue;
            }
            let Some(syntax) = context.syntax(file) else {
                continue;
            };
            // glob import は名前空間をまとめて持ち込むため、個別の path を書いて
            // いなくても `fs::read` などが使える状態になる。glob 自体も違反にする。
            let mut globs = util::GlobImports::default();
            globs.scan(syntax);
            let mut glob_lines = std::collections::BTreeSet::new();
            let mut std_glob = false;
            let mut tokio_glob = false;
            for (prefix, line, column) in &globs.globs {
                let imports_io = IO_ROOTS.contains(&prefix.as_str());
                if prefix == "std" {
                    std_glob = true;
                } else if prefix == "tokio" {
                    tokio_glob = true;
                } else if !imports_io {
                    continue;
                }
                glob_lines.insert(*line);
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    *line,
                    *column,
                    format!("view が `{prefix}::*` を glob import している"),
                    "glob import をやめ、必要な型だけを import する（I/O は state・サービス層へ移す）",
                ));
            }
            let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
                let prefix = util::prefix_of(parts);
                if IO_ROOTS.contains(&prefix.as_str()) {
                    return true;
                }
                let name = parts[0].0.as_str();
                (std_glob || tokio_glob) && IO_NAMES.contains(&name)
            });
            matcher.scan(syntax);
            for (path, line, column) in util::unique_lines(matcher.hits) {
                if glob_lines.contains(&line) {
                    continue;
                }
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    line,
                    column,
                    format!("view が直接 I/O の `{path}` を使っている"),
                    "I/O は state・サービス層へ移し、view は受け取った値だけを描画する",
                ));
            }
        }
        diagnostics
    }
}

fn is_view(path: &str) -> bool {
    if !util::under(path, "crates") {
        return false;
    }
    if VIEW_CRATES
        .iter()
        .any(|directory| util::under(path, directory))
    {
        return true;
    }
    util::has_directory(path, "view")
}
