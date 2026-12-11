//! 各ルールが「違反を検出する」「準拠した入力を通す」ことを固定する。
//!
//! fixture はここで組み立てる。fixture が無いルールは、いずれ静かに発火しなくなる。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;

use arch_checker::{Allowlist, Diagnostic, SourceTree, run};
use tempfile::TempDir;

fn diagnostics(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let directory = TempDir::new().unwrap();
    write_files(directory.path(), files);
    let workspace = SourceTree::load(directory.path()).unwrap();
    run(&workspace, &Allowlist::empty()).unwrap()
}

fn write_files(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

fn hits<'a>(diagnostics: &'a [Diagnostic], rule: &str) -> Vec<&'a Diagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.rule == rule)
        .collect()
}

fn many_lines(count: usize) -> String {
    (0..count).map(|_| "// filler\n").collect()
}

#[test]
fn max_file_lines_flags_351_lines() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/lib.rs", &many_lines(351))]);
    let found = hits(&diagnostics, "common_max_file_lines");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-editor/src/lib.rs");
    assert_eq!(found[0].line, 351);
}

#[test]
fn max_file_lines_passes_350_lines() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/lib.rs", &many_lines(350))]);
    assert!(hits(&diagnostics, "common_max_file_lines").is_empty());
}

#[test]
fn orphan_file_and_directory_is_flagged() {
    let diagnostics = diagnostics(&[
        ("crates/sf-editor/src/state.rs", ""),
        ("crates/sf-editor/src/state/mod.rs", ""),
    ]);
    let found = hits(&diagnostics, "common_no_orphan_file_dir");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-editor/src/state.rs");
}

#[test]
fn single_module_representation_passes() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/state/mod.rs", "")]);
    assert!(hits(&diagnostics, "common_no_orphan_file_dir").is_empty());
}

#[test]
fn deep_super_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/state/mod.rs",
        "use super::super::other::Thing;\n",
    )]);
    let found = hits(&diagnostics, "common_no_deep_super");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].line, found[0].column), (1, 5));
}

#[test]
fn grouped_deep_super_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/state/mod.rs",
        "use super::{super::other::Thing, Local};\n",
    )]);
    assert_eq!(hits(&diagnostics, "common_no_deep_super").len(), 1);
}

#[test]
fn single_super_passes() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/state/mod.rs", "use super::Thing;\n")]);
    assert!(hits(&diagnostics, "common_no_deep_super").is_empty());
}

#[test]
fn protocol_depending_on_host_is_flagged() {
    let diagnostics = diagnostics(&[
        (
            "crates/sf-protocol/Cargo.toml",
            "[package]\nname = \"sf-protocol\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1\"\nsf-host = { path = \"../sf-host\" }\n",
        ),
        ("crates/sf-protocol/src/lib.rs", ""),
    ]);
    let found = hits(&diagnostics, "protocol_no_upstream");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-protocol/Cargo.toml");
    assert_eq!(found[0].line, 7);
}

#[test]
fn protocol_with_pure_dependencies_passes() {
    let diagnostics = diagnostics(&[
        (
            "crates/sf-extension-api/Cargo.toml",
            "[package]\nname = \"sf-extension-api\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1\"\n",
        ),
        ("crates/sf-extension-api/src/lib.rs", ""),
    ]);
    assert!(hits(&diagnostics, "protocol_no_upstream").is_empty());
}

#[test]
fn feature_depending_on_feature_is_flagged() {
    let diagnostics = diagnostics(&[
        (
            "crates/sf-editor/Cargo.toml",
            "[package]\nname = \"sf-editor\"\nversion = \"0.1.0\"\n\n[dependencies]\nsf-terminal = { path = \"../sf-terminal\" }\n",
        ),
        ("crates/sf-editor/src/lib.rs", ""),
    ]);
    let found = hits(&diagnostics, "feature_no_cross_use");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-editor/Cargo.toml");
}

#[test]
fn feature_using_feature_is_flagged() {
    let diagnostics = diagnostics(&[
        (
            "crates/sf-editor/Cargo.toml",
            "[package]\nname = \"sf-editor\"\nversion = \"0.1.0\"\n",
        ),
        (
            "crates/sf-editor/src/lib.rs",
            "use sf_terminal::state::Session;\n",
        ),
    ]);
    let found = hits(&diagnostics, "feature_no_cross_use");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-editor/src/lib.rs");
}

#[test]
fn feature_using_protocol_passes() {
    let diagnostics = diagnostics(&[
        (
            "crates/sf-editor/Cargo.toml",
            "[package]\nname = \"sf-editor\"\nversion = \"0.1.0\"\n",
        ),
        ("crates/sf-editor/src/lib.rs", "use sf_protocol::X;\n"),
    ]);
    assert!(hits(&diagnostics, "feature_no_cross_use").is_empty());
}

#[test]
fn state_importing_gpui_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/state/selection.rs",
        "use gpui::{App, CheckContext};\n",
    )]);
    let found = hits(&diagnostics, "state_no_gpui_import");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 1);
}

#[test]
fn state_without_gpui_passes() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/state/selection.rs",
        "pub struct Selection { pub start: usize }\n",
    )]);
    assert!(hits(&diagnostics, "state_no_gpui_import").is_empty());
}

#[test]
fn view_with_direct_io_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/view/list.rs",
        "fn entries(path: &str) -> usize {\n    std::fs::read_dir(path).map(|dir| dir.count()).unwrap_or(0)\n}\n",
    )]);
    let found = hits(&diagnostics, "view_no_direct_io");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 2);
}

#[test]
fn view_with_grouped_io_import_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/view/list.rs",
        "use std::{fs, process};\n",
    )]);
    assert_eq!(hits(&diagnostics, "view_no_direct_io").len(), 1);
}

#[test]
fn view_with_glob_import_is_flagged() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/view/list.rs", "use std::*;\n")]);
    let found = hits(&diagnostics, "view_no_direct_io");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 1);
}

#[test]
fn view_using_io_through_glob_import_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/view/list.rs",
        "use std::*;\n\nfn entries(path: &str) -> std::io::Result<()> {\n    fs::read(path).map(|_| ())\n}\n",
    )]);
    let found = hits(&diagnostics, "view_no_direct_io");
    assert!(found.iter().any(|diagnostic| diagnostic.line == 4));
}

#[test]
fn nested_module_named_like_a_managed_directory_is_scanned() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/tools/view/list.rs",
        "use std::fs::File;\n",
    )]);
    assert_eq!(hits(&diagnostics, "view_no_direct_io").len(), 1);
}

#[test]
fn workspace_dependency_inheritance_resolves_package_name() {
    let directory = TempDir::new().unwrap();
    write_files(
        directory.path(),
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/sf-protocol\"]\n\n[workspace.dependencies]\nbackend = { package = \"sf-host\", path = \"crates/sf-host\" }\n",
            ),
            (
                "crates/sf-protocol/Cargo.toml",
                "[package]\nname = \"sf-protocol\"\nversion = \"0.1.0\"\n\n[dependencies]\nbackend = { workspace = true }\n",
            ),
            ("crates/sf-protocol/src/lib.rs", ""),
        ],
    );
    let workspace = SourceTree::load(directory.path()).unwrap();
    let diagnostics = run(&workspace, &Allowlist::empty()).unwrap();
    let found = hits(&diagnostics, "protocol_no_upstream");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 6);
}

#[test]
fn dependency_line_prefers_the_matching_table() {
    let manifest = "[package]\nname = \"sf-protocol\"\nversion = \"0.1.0\"\n\n[dev-dependencies]\nsf-host = { path = \"../sf-host\" }\n\n[dependencies]\nserde = \"1\"\nsf-host = { path = \"../sf-host\" }\n";
    let diagnostics = diagnostics(&[
        ("crates/sf-protocol/Cargo.toml", manifest),
        ("crates/sf-protocol/src/lib.rs", ""),
    ]);
    let mut lines = hits(&diagnostics, "protocol_no_upstream")
        .iter()
        .map(|diagnostic| diagnostic.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, vec![6, 10]);
}

#[test]
fn allowlist_outside_legacy_directories_is_rejected() {
    let allowlist = Allowlist::parse(
        "common_max_file_lines crates/sf-protocol/src/text/mod.rs\ncommon_max_file_lines apps/legacy/src/lib.rs\n",
    )
    .unwrap();
    assert_eq!(allowlist.outside_legacy().len(), 1);
}

#[test]
fn ui_kit_is_inspected_as_view() {
    let diagnostics = diagnostics(&[("crates/sf-ui-kit/src/button.rs", "use std::fs::File;\n")]);
    assert_eq!(hits(&diagnostics, "view_no_direct_io").len(), 1);
}

#[test]
fn view_without_io_passes() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/view/list.rs",
        "use crate::state::Entries;\n\npub fn render(entries: &Entries) -> usize {\n    entries.len()\n}\n",
    )]);
    assert!(hits(&diagnostics, "view_no_direct_io").is_empty());
}

#[test]
fn allowlist_suppresses_matching_rule_and_prefix() {
    let directory = TempDir::new().unwrap();
    write_files(
        directory.path(),
        &[
            ("apps/legacy/src/state.rs", ""),
            ("apps/legacy/src/state/mod.rs", "use gpui::App;\n"),
        ],
    );
    let workspace = SourceTree::load(directory.path()).unwrap();
    let allowlist = Allowlist::parse("common_no_orphan_file_dir apps/legacy/\n").unwrap();
    let diagnostics = run(&workspace, &allowlist).unwrap();
    assert!(hits(&diagnostics, "common_no_orphan_file_dir").is_empty());
}

#[test]
fn allowlist_rejects_unknown_rule_and_stale_path() {
    let allowlist = Allowlist::parse("unknown_rule apps/\ncommon_max_file_lines gone/\n").unwrap();
    assert_eq!(allowlist.unknown_rules(arch_checker::rule_ids()).len(), 1);
    let existing = ["apps".to_string()].into_iter().collect();
    assert_eq!(allowlist.stale_paths(&existing).len(), 1);
}
