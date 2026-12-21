use super::*;

#[test]
fn workspace_location_does_not_change_its_identity() {
    let workspace = Workspace {
        id: WorkspaceId::new("workspace-1"),
        project_id: ProjectId::new("project-1"),
        root: PathBuf::from("repo"),
        location: WorkspaceLocation::Worktree {
            branch: "task/one".to_owned(),
        },
        capabilities: WorkspaceCapabilities::local_files(),
        lifecycle: WorkspaceLifecycle::Open,
    };
    assert_eq!(workspace.id.as_str(), "workspace-1");
    assert!(matches!(
        workspace.location,
        WorkspaceLocation::Worktree { .. }
    ));
}

#[test]
fn search_errors_keep_their_classification() {
    assert_eq!(
        SearchError::disconnected("offline").kind(),
        SearchErrorKind::Disconnected
    );
    assert_eq!(
        SearchError::permission_denied("denied").kind(),
        SearchErrorKind::PermissionDenied
    );
    assert_eq!(
        SearchError::cancelled("cancelled").kind(),
        SearchErrorKind::Cancelled
    );
    assert_eq!(SearchError::new("failed").kind(), SearchErrorKind::Failed);
    assert_eq!(SearchError::new("failed").to_string(), "failed");
}

#[test]
fn identity_display_name_uses_the_root_name_when_the_name_is_empty() {
    let identity = WorkspaceIdentity {
        id: WorkspaceId::new("workspace-1"),
        name: " ".to_owned(),
        root_name: "checkout".to_owned(),
    };
    assert_eq!(identity.display_name(), "checkout");
}

#[test]
fn tree_order_puts_directories_before_files() {
    assert_eq!(
        compare_tree_entries(true, "zeta", false, "alpha"),
        Ordering::Less
    );
    assert_eq!(
        compare_tree_entries(false, "alpha", true, "zeta"),
        Ordering::Greater
    );
}

#[test]
fn tree_order_ignores_case_and_breaks_ties_by_the_original_name() {
    assert_eq!(
        compare_tree_entries(false, "AGENTS.md", false, "assets"),
        Ordering::Less
    );
    assert_eq!(
        compare_tree_entries(false, "Cargo.lock", false, "clippy.toml"),
        Ordering::Less
    );
    assert_eq!(compare_file_names("README.md", "readme.md"), Ordering::Less);
    assert_eq!(
        compare_file_names("readme.md", "README.md"),
        Ordering::Greater
    );
    assert_eq!(compare_file_names("src", "src"), Ordering::Equal);
}

fn entry(relative: &str, kind: FileEntryKind, depth: usize) -> FileEntry {
    FileEntry {
        path: PathBuf::from(relative),
        relative_path: PathBuf::from(relative),
        kind,
        depth,
    }
}

fn relatives(entries: &[FileEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| entry.relative_path.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn merge_replaces_existing_descendants_and_keeps_pre_order() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("src/main.rs", FileEntryKind::File, 1),
        entry("docs", FileEntryKind::Directory, 0),
        entry("docs/guide.md", FileEntryKind::File, 1),
        entry("note.md", FileEntryKind::File, 0),
    ];
    merge_tree_children(
        &mut entries,
        Path::new("src"),
        vec![
            entry("src/lib.rs", FileEntryKind::File, 1),
            entry("src/parser", FileEntryKind::Directory, 1),
        ],
    );
    assert_eq!(
        relatives(&entries),
        [
            "src",
            "src/lib.rs",
            "src/parser",
            "docs",
            "docs/guide.md",
            "note.md"
        ]
    );
}

#[test]
fn merge_stops_replacing_at_the_first_shallower_entry() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("src/parser", FileEntryKind::Directory, 1),
        entry("src/parser/a.rs", FileEntryKind::File, 2),
        entry("src/lib.rs", FileEntryKind::File, 1),
        entry("note.md", FileEntryKind::File, 0),
    ];
    merge_tree_children(
        &mut entries,
        Path::new("src/parser"),
        vec![entry("src/parser/b.rs", FileEntryKind::File, 2)],
    );
    assert_eq!(
        relatives(&entries),
        [
            "src",
            "src/parser",
            "src/parser/b.rs",
            "src/lib.rs",
            "note.md"
        ]
    );
}

#[test]
fn merge_appends_children_after_a_directory_without_descendants() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("note.md", FileEntryKind::File, 0),
    ];
    merge_tree_children(
        &mut entries,
        Path::new("src"),
        vec![entry("src/main.rs", FileEntryKind::File, 1)],
    );
    assert_eq!(relatives(&entries), ["src", "src/main.rs", "note.md"]);
}

#[test]
fn merge_with_empty_children_removes_existing_descendants() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("src/main.rs", FileEntryKind::File, 1),
        entry("note.md", FileEntryKind::File, 0),
    ];
    merge_tree_children(&mut entries, Path::new("src"), Vec::new());
    assert_eq!(relatives(&entries), ["src", "note.md"]);
}

#[test]
fn merge_does_nothing_when_the_directory_is_missing() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("note.md", FileEntryKind::File, 0),
    ];
    let before = entries.clone();
    merge_tree_children(
        &mut entries,
        Path::new("missing"),
        vec![entry("missing/a.rs", FileEntryKind::File, 1)],
    );
    assert_eq!(entries, before);
}

#[test]
fn merge_root_keeps_surviving_subtrees_and_prunes_vanished_nodes() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("src/main.rs", FileEntryKind::File, 1),
        entry("docs", FileEntryKind::Directory, 0),
        entry("docs/guide.md", FileEntryKind::File, 1),
        entry("note.md", FileEntryKind::File, 0),
    ];
    // docs は無くなり、assets が新しく現れ、順序も Host の返す順に従う。
    merge_root_children(
        &mut entries,
        vec![
            entry("assets", FileEntryKind::Directory, 0),
            entry("src", FileEntryKind::Directory, 0),
            entry("note.md", FileEntryKind::File, 0),
        ],
    );
    assert_eq!(
        relatives(&entries),
        ["assets", "src", "src/main.rs", "note.md"]
    );
}

#[test]
fn merge_root_drops_descendants_when_the_node_kind_changes() {
    let mut entries = vec![
        entry("src", FileEntryKind::Directory, 0),
        entry("src/main.rs", FileEntryKind::File, 1),
    ];
    // ディレクトリだった src がファイルに変わった場合、子孫を引き継がない。
    merge_root_children(&mut entries, vec![entry("src", FileEntryKind::File, 0)]);
    assert_eq!(relatives(&entries), ["src"]);
    assert_eq!(entries[0].kind, FileEntryKind::File);
}
