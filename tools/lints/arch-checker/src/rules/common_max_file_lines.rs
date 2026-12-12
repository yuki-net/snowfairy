//! 1 ファイルの行数上限。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "common_max_file_lines";

pub const LIMIT: usize = 350;

pub struct MaxFileLines;

pub static RULE: MaxFileLines = MaxFileLines;

impl Rule for MaxFileLines {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        context
            .workspace
            .files()
            .iter()
            .filter(|file| context.checkable(ID, file.relative()) && file.line_count() > LIMIT)
            .map(|file| {
                Diagnostic::new(
                    ID,
                    file.relative(),
                    LIMIT + 1,
                    1,
                    format!(
                        "ファイルが {LIMIT} 行を超えている（{} 行）",
                        file.line_count()
                    ),
                    "test module・型ごとの impl・view の部品を別ファイルへ分ける",
                )
            })
            .collect()
    }
}
