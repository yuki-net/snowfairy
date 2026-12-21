use super::*;
use sf_protocol::workspace::WorkspaceRepository;

#[test]
fn local_repository_round_trips_and_detects_conflicts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("note.md");
    let repository = LocalWorkspaceRepository::default();

    let saved = repository.write_file(&path, b"# Hello\n", None).unwrap();
    assert_eq!(repository.read_file(&path).unwrap().bytes, b"# Hello\n");

    fs::write(&path, b"external").unwrap();
    assert!(
        repository
            .write_file(&path, b"local", Some(&saved))
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), b"external");
}

#[test]
fn list_children_returns_sorted_immediate_entries() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir(directory.path().join("z-directory")).unwrap();
    fs::create_dir_all(directory.path().join("nested").join("ignored")).unwrap();
    fs::write(directory.path().join("a-file"), b"file").unwrap();

    let entries = LocalWorkspaceRepository::default()
        .list_children(directory.path())
        .unwrap();

    assert_eq!(
        entries,
        vec![
            WorkspaceEntry {
                name: "a-file".to_owned(),
                kind: WorkspaceEntryKind::File,
            },
            WorkspaceEntry {
                name: "nested".to_owned(),
                kind: WorkspaceEntryKind::Directory,
            },
            WorkspaceEntry {
                name: "z-directory".to_owned(),
                kind: WorkspaceEntryKind::Directory,
            },
        ]
    );
}

#[cfg(unix)]
#[test]
fn list_children_classifies_symlinks_without_following_them() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("target"), b"file").unwrap();
    symlink(
        directory.path().join("target"),
        directory.path().join("link"),
    )
    .unwrap();

    let entries = LocalWorkspaceRepository::default()
        .list_children(directory.path())
        .unwrap();

    assert_eq!(entries[0].name, "link");
    assert_eq!(entries[0].kind, WorkspaceEntryKind::Symlink);
    assert_eq!(entries[1].kind, WorkspaceEntryKind::File);
}

#[cfg(unix)]
#[test]
fn list_children_rejects_non_utf8_names_as_document_errors() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let directory = tempfile::tempdir().unwrap();
    let name = OsString::from_vec(vec![b'i', b'n', b'v', b'a', b'l', b'i', b'd', 0xff]);
    fs::write(directory.path().join(name), b"file").unwrap();

    let error = LocalWorkspaceRepository::default()
        .list_children(directory.path())
        .unwrap_err();
    assert_eq!(error.kind(), sf_protocol::document::DocumentErrorKind::Io);
}

#[test]
fn list_children_maps_directory_io_errors_to_document_errors() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("file");
    fs::write(&file, b"not a directory").unwrap();

    let error = LocalWorkspaceRepository::default()
        .list_children(&file)
        .unwrap_err();
    assert_eq!(error.kind(), sf_protocol::document::DocumentErrorKind::Io);
}

// ツリー一覧は .git / target / .DS_Store も除外しない方針へ変更した。
#[test]
fn file_tree_uses_real_paths_and_includes_internal_directories() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir_all(directory.path().join("src")).unwrap();
    fs::create_dir_all(directory.path().join("target")).unwrap();
    fs::write(directory.path().join("src").join("main.rs"), "fn main() {}").unwrap();
    fs::write(directory.path().join("target").join("hidden"), "x").unwrap();

    let repository = LocalWorkspaceRepository::default();
    let root = repository
        .list_child_entries(directory.path(), None)
        .unwrap();
    // root には src と target のディレクトリが並ぶ（除外しない）。
    assert_eq!(
        root.iter()
            .map(|entry| entry.relative_path.as_path())
            .collect::<Vec<_>>(),
        vec![Path::new("src"), Path::new("target")]
    );
    // 展開した directory の子も除外しない。
    let target = repository
        .list_child_entries(directory.path(), Some(Path::new("target")))
        .unwrap();
    assert!(
        target
            .iter()
            .any(|entry| entry.relative_path == Path::new("target/hidden"))
    );
    let src = repository
        .list_child_entries(directory.path(), Some(Path::new("src")))
        .unwrap();
    assert!(
        src.iter()
            .any(|entry| entry.relative_path == Path::new("src/main.rs"))
    );
}
