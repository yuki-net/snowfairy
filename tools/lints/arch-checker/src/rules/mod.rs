//! ルールの登録と実行。
//!
//! 1 ルール 1 ファイル。file 名・`ID`・`docs/rules/<ID>.md` の 3 つを揃える。
//! 揃っているかは `tests/catalog.rs` が検査する。

mod common_max_file_lines;
mod common_no_deep_super;
mod common_no_orphan_file_dir;
mod feature_no_cross_use;
mod protocol_no_upstream;
mod state_no_gpui_import;
mod util;
mod view_no_direct_io;

use std::cell::RefCell;

use crate::{Allowlist, Diagnostic, SourceFile, SourceTree};

pub use common_max_file_lines::LIMIT as MAX_FILE_LINES;

/// ルールに渡す検査対象と暫定除外。
pub struct CheckContext<'a> {
    pub workspace: &'a SourceTree,
    allowlist: &'a Allowlist,
    errors: RefCell<Vec<String>>,
}

impl<'a> CheckContext<'a> {
    pub fn new(workspace: &'a SourceTree, allowlist: &'a Allowlist) -> Self {
        Self {
            workspace,
            allowlist,
            errors: RefCell::new(Vec::new()),
        }
    }

    /// この path をこのルールで検査してよいか。除外された file は解析もしない。
    pub fn checkable(&self, rule: &str, path: &str) -> bool {
        !self.allowlist.allows(rule, path)
    }

    /// 構文木。解析できない file は握り潰さず、実行全体を失敗させる。
    pub fn syntax<'b>(&self, file: &'b SourceFile) -> Option<&'b syn::File> {
        match file.syntax() {
            Ok(syntax) => Some(syntax),
            Err(error) => {
                self.errors
                    .borrow_mut()
                    .push(format!("{}: 構文解析できない: {error}", file.relative()));
                None
            }
        }
    }

    fn take_errors(&self) -> Vec<String> {
        self.errors.borrow_mut().drain(..).collect()
    }
}

pub trait Rule: Sync {
    fn id(&self) -> &'static str;
    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic>;
}

static RULES: &[&dyn Rule] = &[
    &common_max_file_lines::RULE,
    &common_no_deep_super::RULE,
    &common_no_orphan_file_dir::RULE,
    &feature_no_cross_use::RULE,
    &protocol_no_upstream::RULE,
    &state_no_gpui_import::RULE,
    &view_no_direct_io::RULE,
];

pub fn rules() -> &'static [&'static dyn Rule] {
    RULES
}

pub fn rule_ids() -> &'static [&'static str] {
    &[
        common_max_file_lines::ID,
        common_no_deep_super::ID,
        common_no_orphan_file_dir::ID,
        feature_no_cross_use::ID,
        protocol_no_upstream::ID,
        state_no_gpui_import::ID,
        view_no_direct_io::ID,
    ]
}

/// 全ルールを 1 度ずつ走らせ、除外を適用して返す。
pub fn run(workspace: &SourceTree, allowlist: &Allowlist) -> Result<Vec<Diagnostic>, String> {
    let context = CheckContext::new(workspace, allowlist);
    let mut diagnostics = Vec::new();
    for rule in rules() {
        for diagnostic in rule.check(&context) {
            if allowlist.allows(diagnostic.rule, &diagnostic.path) {
                continue;
            }
            diagnostics.push(diagnostic);
        }
    }
    let errors = context.take_errors();
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    // 出力順を固定する（CI のログと差分を安定させる）。
    diagnostics.sort_by(|left, right| {
        (left.path.as_str(), left.line, left.rule).cmp(&(
            right.path.as_str(),
            right.line,
            right.rule,
        ))
    });
    Ok(diagnostics)
}
