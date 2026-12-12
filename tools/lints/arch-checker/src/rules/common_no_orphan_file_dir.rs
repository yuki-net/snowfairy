//! 同名ファイルとディレクトリの二重構造（`foo.rs` と `foo/`）の禁止。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "common_no_orphan_file_dir";

pub struct NoOrphanFileDir;

pub static RULE: NoOrphanFileDir = NoOrphanFileDir;

impl Rule for NoOrphanFileDir {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let directories = context.workspace.directories();
        context
            .workspace
            .files()
            .iter()
            .filter(|file| {
                let Some(stem) = file.relative().strip_suffix(".rs") else {
                    return false;
                };
                context.checkable(ID, file.relative()) && directories.contains(stem)
            })
            .map(|file| {
                Diagnostic::new(
                    ID,
                    file.relative(),
                    1,
                    1,
                    "同名のディレクトリとファイルが並んでいる（`foo.rs` と `foo/`）",
                    "`foo.rs` を `foo/mod.rs` へ移すか、ディレクトリ側を別名に分ける",
                )
            })
            .collect()
    }
}
