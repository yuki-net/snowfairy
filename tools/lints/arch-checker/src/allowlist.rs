//! 移行過渡期の暫定除外リスト。
//!
//! 旧構成（`apps/`, `client/`, `host/`, `protocol/`, `external-extensions/`）は
//! `crates/sf-*` へ移すまで新ルールを満たせない。移設が終わるまではその
//! ディレクトリ配下だけを明示的に除外し、**新規の違反は即座に落とす**。
//! 移設完了後に Issue #655 でこの file ごと削除する。
//!
//! 形式（1 行 1 件）:
//!
//! ```text
//! <rule_id> <path>
//! ```
//!
//! `<path>` の末尾が `/` なら前方一致、それ以外は完全一致。
//! `#` から行末まではコメント。

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub struct Allowlist {
    entries: Vec<Entry>,
}

/// 移設前のディレクトリ。allowlist はこの配下の既存違反だけを許す。
/// 新しい構成（`crates/`）の違反をここで隠せないようにする。
pub const LEGACY_PREFIXES: &[&str] = &[
    "apps/",
    "client/",
    "host/",
    "protocol/",
    "external-extensions/",
];

struct Entry {
    rule: String,
    path: String,
    line: usize,
}

impl Allowlist {
    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("{}: 読めない: {error}", path.display()))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut entries = Vec::new();
        for (index, raw) in text.lines().enumerate() {
            let content = raw.split('#').next().unwrap_or("").trim();
            if content.is_empty() {
                continue;
            }
            let mut parts = content.split_whitespace();
            let (Some(rule), Some(path)) = (parts.next(), parts.next()) else {
                return Err(format!(
                    "allowlist {} 行目: `<rule_id> <path>` の形で書く: {raw}",
                    index + 1
                ));
            };
            if parts.next().is_some() {
                return Err(format!(
                    "allowlist {} 行目: 余分な列がある。理由は `#` の後ろに書く: {raw}",
                    index + 1
                ));
            }
            entries.push(Entry {
                rule: rule.to_string(),
                path: path.replace('\\', "/"),
                line: index + 1,
            });
        }
        Ok(Self { entries })
    }

    pub fn allows(&self, rule: &str, path: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.rule == rule && matches(entry, path))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 登録済みでないルール ID を指す行（typo で検査を黙って無効化させない）。
    pub fn unknown_rules(&self, known: &[&str]) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| !known.contains(&entry.rule.as_str()))
            .map(|entry| format!("{} 行目: 未知の rule_id `{}`", entry.line, entry.rule))
            .collect()
    }

    /// 実在しない path を指す行。移設で消えた除外を残さない。
    pub fn stale_paths(&self, existing: &BTreeSet<String>) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| !exists(entry, existing))
            .map(|entry| format!("{} 行目: `{}` が存在しない", entry.line, entry.path))
            .collect()
    }

    /// 旧構成のディレクトリ配下ではない行。新しい違反を allowlist で隠せないようにする。
    pub fn outside_legacy(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| {
                !LEGACY_PREFIXES
                    .iter()
                    .any(|prefix| entry.path.starts_with(prefix))
            })
            .map(|entry| {
                format!(
                    "{} 行目: `{}` は旧構成（{}）の配下ではない",
                    entry.line,
                    entry.path,
                    LEGACY_PREFIXES.join(", ")
                )
            })
            .collect()
    }
}

fn matches(entry: &Entry, path: &str) -> bool {
    if entry.path.ends_with('/') {
        path.starts_with(entry.path.as_str())
    } else {
        path == entry.path
    }
}

fn exists(entry: &Entry, existing: &BTreeSet<String>) -> bool {
    if entry.path.ends_with('/') {
        let prefix = entry.path.trim_end_matches('/');
        existing
            .iter()
            .any(|path| path == prefix || path.starts_with(&entry.path))
    } else {
        existing.contains(entry.path.as_str())
    }
}
