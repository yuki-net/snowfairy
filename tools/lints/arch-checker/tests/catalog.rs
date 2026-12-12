//! ルール実装と理由カタログ（`docs/rules/*.md`）の 1 対 1 整合を検査する。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use arch_checker::{Allowlist, SourceTree, rule_ids, run};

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

fn allowlist_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("migration-allowlist.txt")
}

#[test]
fn every_rule_has_a_catalog() {
    for id in rule_ids() {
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
}

#[test]
fn every_catalog_has_a_rule() {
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
    let implemented = rule_ids()
        .iter()
        .map(|id| id.to_string())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        documented, implemented,
        "docs/rules と実装済みルールが一致しない"
    );
}

#[test]
fn rule_ids_are_unique() {
    let ids = rule_ids().iter().collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), rule_ids().len(), "rule_id が重複している");
}

#[test]
fn allowlist_uses_known_rules_and_existing_paths() {
    let workspace = SourceTree::load(&repository_root()).expect("workspace を読める");
    let allowlist = Allowlist::load(&allowlist_path()).expect("allowlist を読める");
    assert_eq!(
        allowlist.unknown_rules(rule_ids()),
        Vec::<String>::new(),
        "allowlist が未知の rule_id を指している"
    );
    let mut existing = BTreeSet::new();
    for file in workspace.files() {
        existing.insert(file.relative().to_string());
    }
    for directory in workspace.directories() {
        existing.insert(directory.clone());
    }
    for krate in workspace.crates() {
        existing.insert(krate.manifest_path.clone());
    }
    assert_eq!(
        allowlist.stale_paths(&existing),
        Vec::<String>::new(),
        "allowlist が存在しない path を指している"
    );
    assert_eq!(
        allowlist.outside_legacy(),
        Vec::<String>::new(),
        "allowlist が旧構成ではない path を指している"
    );
}

#[test]
fn repository_has_no_violation() {
    let workspace = SourceTree::load(&repository_root()).expect("workspace を読める");
    let allowlist = Allowlist::load(&allowlist_path()).expect("allowlist を読める");
    let diagnostics = run(&workspace, &allowlist).expect("検査できる");
    let rendered = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.render())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(diagnostics.is_empty(), "{rendered}");
}
