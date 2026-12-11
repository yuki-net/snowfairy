//! crates/sf-* のアーキテクチャ規則を構文木と path から検査する。
//!
//! ルール実装は `rules/` に 1 ルール 1 ファイルで置き、理由カタログ
//! `tools/lints/docs/rules/<rule_id>.md` と 1 対 1 で対応させる。対応は
//! `tests/catalog.rs` が検査する。ルールを足すときは両方を同じ変更で足す。

mod allowlist;
mod report;
mod rules;
mod workspace;

pub use allowlist::Allowlist;
pub use report::{Diagnostic, ReportFormat};
pub use rules::{MAX_FILE_LINES, rule_ids, rules, run};
pub use workspace::{CrateInfo, Dependency, SourceFile, SourceTree};
