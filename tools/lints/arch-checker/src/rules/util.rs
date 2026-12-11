//! ルール実装で共有する path・構文の判定。

use syn::visit::{self, Visit};

/// `path` がディレクトリ `directory` の中にあるか（`directory` は `/` 区切り、末尾 `/` なし）。
pub fn under(path: &str, directory: &str) -> bool {
    directory.is_empty()
        || path == directory
        || path
            .strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// path のいずれかの要素が `name` と完全一致するか。
pub fn has_directory(path: &str, name: &str) -> bool {
    path.split('/').any(|part| part == name)
}

/// span の開始位置を rustc と同じ 1 始まりの `(line, column)` にする。
pub fn location(span: proc_macro2::Span) -> (usize, usize) {
    let start = span.start();
    (start.line, start.column + 1)
}

/// `use` の木を、group を展開した個々の path にする
/// （`use std::{fs, process}` → `std::fs` と `std::process`）。
pub fn expand_use_tree(tree: &syn::UseTree) -> Vec<Vec<(String, proc_macro2::Span)>> {
    let mut found = Vec::new();
    expand_into(tree, &mut Vec::new(), &mut found);
    found
}

fn expand_into(
    tree: &syn::UseTree,
    prefix: &mut Vec<(String, proc_macro2::Span)>,
    found: &mut Vec<Vec<(String, proc_macro2::Span)>>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            prefix.push((path.ident.to_string(), path.ident.span()));
            expand_into(&path.tree, prefix, found);
            prefix.pop();
        }
        syn::UseTree::Name(name) => {
            prefix.push((name.ident.to_string(), name.ident.span()));
            found.push(prefix.clone());
            prefix.pop();
        }
        syn::UseTree::Rename(rename) => {
            prefix.push((rename.ident.to_string(), rename.ident.span()));
            found.push(prefix.clone());
            prefix.pop();
        }
        syn::UseTree::Glob(glob) => {
            prefix.push(("*".to_string(), glob.star_token.span));
            found.push(prefix.clone());
            prefix.pop();
        }
        syn::UseTree::Group(group) => {
            for item in &group.items {
                expand_into(item, prefix, found);
            }
        }
    }
}

/// 式・型の中の path を先頭 2 要素までで照合する visitor。
pub struct Matcher<F> {
    predicate: F,
    /// (一致した path の表記, line, column)
    pub hits: Vec<(String, usize, usize)>,
}

impl<F> Matcher<F>
where
    F: Fn(&[(String, proc_macro2::Span)]) -> bool,
{
    pub fn new(predicate: F) -> Self {
        Self {
            predicate,
            hits: Vec::new(),
        }
    }

    /// ファイル全体を走査する。
    pub fn scan(&mut self, file: &syn::File) {
        self.visit_file(file);
    }

    fn record(&mut self, parts: &[(String, proc_macro2::Span)]) {
        if parts.is_empty() || !(self.predicate)(parts) {
            return;
        }
        let (line, column) = location(parts[0].1);
        let rendered = parts
            .iter()
            .map(|(part, _)| part.as_str())
            .collect::<Vec<_>>()
            .join("::");
        self.hits.push((rendered, line, column));
    }
}

impl<F> Visit<'_> for Matcher<F>
where
    F: Fn(&[(String, proc_macro2::Span)]) -> bool,
{
    fn visit_path(&mut self, node: &syn::Path) {
        let parts = node
            .segments
            .iter()
            .take(2)
            .map(|segment| (segment.ident.to_string(), segment.ident.span()))
            .collect::<Vec<_>>();
        self.record(&parts);
        visit::visit_path(self, node);
    }

    fn visit_use_tree(&mut self, node: &syn::UseTree) {
        // group を展開して 1 度に記録する。既定の再帰は使わない（二重に拾う）。
        for path in expand_use_tree(node) {
            self.record(&path);
        }
    }
}

/// 同じ行で複数の path が当たったときに 1 件へまとめる。
/// `use gpui::{App, Context};` は 1 行 1 違反として報告する。
pub fn unique_lines(hits: Vec<(String, usize, usize)>) -> Vec<(String, usize, usize)> {
    let mut seen = std::collections::BTreeSet::new();
    hits.into_iter()
        .filter(|(_, line, _)| seen.insert(*line))
        .collect()
}

/// `use std::*;` のような glob import を集める。glob は名前空間をまとめて
/// 持ち込むため、個別の path を書いていなくても I/O が使える状態になる。
#[derive(Default)]
pub struct GlobImports {
    /// (取り込んだ module の path, line, column)
    pub globs: Vec<(String, usize, usize)>,
}

impl Visit<'_> for GlobImports {
    fn visit_use_tree(&mut self, node: &syn::UseTree) {
        for path in expand_use_tree(node) {
            let Some((part, span)) = path.last() else {
                continue;
            };
            if part != "*" || path.len() < 2 {
                continue;
            }
            let prefix = path[..path.len() - 1]
                .iter()
                .map(|(part, _)| part.as_str())
                .collect::<Vec<_>>()
                .join("::");
            let (line, column) = location(*span);
            self.globs.push((prefix, line, column));
        }
    }
}

impl GlobImports {
    pub fn scan(&mut self, file: &syn::File) {
        self.visit_file(file);
    }
}

/// 先頭 2 要素を `::` で連結した表記（`std::fs::read` → `std::fs`）。
pub fn prefix_of(parts: &[(String, proc_macro2::Span)]) -> String {
    parts
        .iter()
        .take(2)
        .map(|(part, _)| part.as_str())
        .collect::<Vec<_>>()
        .join("::")
}
