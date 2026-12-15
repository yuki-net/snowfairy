use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::Arc,
};

use sf_host_runtime::{PathProbe, PathSecurityError, WorkspacePathResolver};
use sf_protocol::wire::WorkspaceRelativePath;

struct StdProbe;

impl PathProbe for StdProbe {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        fs::canonicalize(path)
    }

    fn exists_no_follow(&self, path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn is_directory(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

fn resolver(root: &Path) -> WorkspacePathResolver {
    WorkspacePathResolver::new(root.to_owned(), Arc::new(StdProbe)).unwrap()
}

#[test]
fn existing_and_new_paths_remain_inside_workspace() {
    let workspace = tempfile::tempdir().unwrap();
    fs::create_dir(workspace.path().join("src")).unwrap();
    fs::write(workspace.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    let resolver = resolver(workspace.path());

    let existing = resolver
        .resolve_existing(&WorkspaceRelativePath::parse("src/main.rs").unwrap())
        .unwrap();
    let new_file = resolver
        .resolve_new_file(&WorkspaceRelativePath::parse("src/new.rs").unwrap())
        .unwrap();

    assert!(existing.starts_with(resolver.root()));
    assert!(new_file.starts_with(resolver.root()));
}

#[test]
fn terminal_working_directory_must_be_a_directory() {
    let workspace = tempfile::tempdir().unwrap();
    fs::write(workspace.path().join("file.txt"), "not a directory").unwrap();
    let resolver = resolver(workspace.path());

    assert!(matches!(
        resolver.resolve_directory(Some(&WorkspaceRelativePath::parse("file.txt").unwrap())),
        Err(PathSecurityError::InvalidDirectory)
    ));
}

#[test]
fn symlink_escape_is_rejected_when_platform_allows_symlinks() {
    let workspace = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let outside_file = outside.path().join("secret.txt");
    fs::write(&outside_file, "secret").unwrap();
    let link = workspace.path().join("linked-secret.txt");

    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_file, &link).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(&outside_file, &link).is_err() {
        return;
    }

    let resolver = resolver(workspace.path());
    assert!(matches!(
        resolver.resolve_existing(&WorkspaceRelativePath::parse("linked-secret.txt").unwrap()),
        Err(PathSecurityError::WorkspaceEscape)
    ));
}

#[test]
fn dangling_symlink_cannot_be_reused_as_new_file() {
    let workspace = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let outside_file = outside.path().join("not-created.txt");
    let link = workspace.path().join("new.txt");

    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_file, &link).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_file(&outside_file, &link).is_err() {
        return;
    }

    let resolver = resolver(workspace.path());
    assert!(
        resolver
            .resolve_new_file(&WorkspaceRelativePath::parse("new.txt").unwrap())
            .is_err()
    );
}

#[test]
fn scoped_path_resolves_missing_nested_tail_without_relaxing_file_creation() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("existing")).unwrap();
    let resolver = resolver(root.path());
    for relative in ["removed/nested/file.txt", "existing/removed/file.txt"] {
        let path = WorkspaceRelativePath::parse(relative).unwrap();
        assert_eq!(
            resolver.resolve_scoped_path(&path).unwrap(),
            resolver.root().join(relative)
        );
        assert!(resolver.resolve_new_file(&path).is_err());
    }
}

#[test]
fn scoped_path_does_not_treat_regular_files_as_missing_directories() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("file.txt"), "data").unwrap();
    let resolver = resolver(root.path());
    assert!(
        resolver
            .resolve_scoped_path(&WorkspaceRelativePath::parse("file.txt/missing.txt").unwrap())
            .is_err()
    );
    assert_eq!(
        resolver
            .resolve_scoped_path(&WorkspaceRelativePath::parse("file.txt").unwrap())
            .unwrap(),
        resolver.root().join("file.txt")
    );
}

#[cfg(any(unix, windows))]
fn symlink_directory(target: &std::path::Path, link: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).unwrap();
        true
    }
    #[cfg(windows)]
    {
        match std::os::windows::fs::symlink_dir(target, link) {
            Ok(()) => true,
            Err(error) if error.kind() == ErrorKind::PermissionDenied => false,
            Err(error) => panic!("symlink 作成失敗: {error}"),
        }
    }
}

#[test]
#[cfg(any(unix, windows))]
fn scoped_path_rejects_external_and_dangling_directory_symlinks_with_missing_tail() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    if !symlink_directory(outside.path(), &root.path().join("escape")) {
        return;
    }
    assert!(symlink_directory(
        &outside.path().join("nonexistent"),
        &root.path().join("dangling")
    ));
    let resolver = resolver(root.path());
    assert!(matches!(
        resolver.resolve_scoped_path(
            &WorkspaceRelativePath::parse("escape/deleted/nested/file.txt").unwrap()
        ),
        Err(PathSecurityError::WorkspaceEscape)
    ));
    for relative in ["dangling", "dangling/deleted/file.txt"] {
        assert!(
            resolver
                .resolve_scoped_path(&WorkspaceRelativePath::parse(relative).unwrap())
                .is_err()
        );
    }
}

#[test]
#[cfg(any(unix, windows))]
fn scoped_path_preserves_safe_internal_directory_symlinks() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("target")).unwrap();
    if !symlink_directory(&root.path().join("target"), &root.path().join("alias")) {
        return;
    }
    let resolver = resolver(root.path());
    assert_eq!(
        resolver
            .resolve_scoped_path(&WorkspaceRelativePath::parse("alias/deleted/file.txt").unwrap())
            .unwrap(),
        resolver.root().join("target/deleted/file.txt")
    );
}
