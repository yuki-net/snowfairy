//! ルール実装と理由カタログ（`docs/rules/*.md`）の 1 対 1 整合を検査する。
//!
//! arch-checker のルールは `docs/rules/<id>.md` を 1 つ持つ。カタログが「実装だけ」
//! 「ドキュメントだけ」にならないよう、両方向を突き合わせる。dylint のルールは
//! 別リポジトリ sf-lints が同じ検査を持つ。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use arch_checker::{SourceTree, rule_ids, run};

const SECTIONS: &[&str] = &["## What it does", "## Why", "## Bad", "## How to fix"];

fn repository_root() -> PathBuf {
    // tools/lints/arch-checker -> tools/lints -> tools -> リポジトリルート
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("crate は tools/lints/arch-checker にある")
        .to_path_buf()
}

fn catalog_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/rules")
}

/// `docs/rules/*.md` の id。
fn documented_rules() -> BTreeSet<String> {
    let mut documented = BTreeSet::new();
    for entry in fs::read_dir(catalog_directory()).expect("docs/rules を読める") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|extension| extension == "md") {
            let stem = path
                .file_stem()
                .expect("stem")
                .to_str()
                .expect("utf-8")
                .to_string();
            documented.insert(stem);
        }
    }
    documented
}

fn validate_catalog(id: &str) {
    let path = catalog_directory().join(format!("{id}.md"));
    let text =
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let positions = SECTIONS
        .iter()
        .map(|section| {
            text.find(section)
                .unwrap_or_else(|| panic!("{}: `{section}` が無い", path.display()))
        })
        .collect::<Vec<_>>();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{}: 見出しの順序が違う",
        path.display()
    );
    for (index, section) in SECTIONS.iter().enumerate() {
        let start = positions[index] + section.len();
        let end = positions.get(index + 1).copied().unwrap_or(text.len());
        let body = &text[start..end];
        assert!(
            body.lines().any(|line| !line.trim().is_empty()),
            "{}: `{section}` の本文が空",
            path.display()
        );
    }
}

#[test]
fn every_rule_has_a_catalog() {
    for id in rule_ids() {
        validate_catalog(id);
    }
}

#[test]
fn every_catalog_has_a_rule() {
    let implemented = rule_ids()
        .iter()
        .map(|id| id.to_string())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        documented_rules(),
        implemented,
        "docs/rules と arch-checker のルールが一致しない"
    );
}

#[test]
fn rule_ids_are_unique() {
    let ids = rule_ids().iter().collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), rule_ids().len(), "rule_id が重複している");
}

#[test]
fn repository_has_no_violation() {
    let workspace = SourceTree::load(&repository_root()).expect("workspace を読める");
    let diagnostics = run(&workspace).expect("検査できる");
    let rendered = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.render())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(diagnostics.is_empty(), "{rendered}");
}
