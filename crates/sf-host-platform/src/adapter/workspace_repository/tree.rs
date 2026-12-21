//! Workspace のツリー一覧を返す `WorkspaceRepository` の実装。

use std::fs;
use std::path::Path;

use sf_protocol::workspace::{
    FileEntry, FileEntryKind, WorkspaceError, WorkspaceRepository, compare_tree_entries,
};

use super::LocalWorkspaceRepository;

impl WorkspaceRepository for LocalWorkspaceRepository {
    fn list_child_entries(
        &self,
        root: &Path,
        directory: Option<&Path>,
    ) -> Result<Vec<FileEntry>, WorkspaceError> {
        let depth = directory.map(|path| path.components().count()).unwrap_or(0);
        let directory = directory
            .map(|path| root.join(path))
            .unwrap_or_else(|| root.to_owned());
        let read_dir =
            fs::read_dir(&directory).map_err(|error| WorkspaceError::new(error.to_string()))?;
        let mut children = read_dir.filter_map(Result::ok).collect::<Vec<_>>();
        children.sort_by(|left, right| {
            compare_tree_entries(
                left.file_type().is_ok_and(|kind| kind.is_dir()),
                &left.file_name().to_string_lossy(),
                right.file_type().is_ok_and(|kind| kind.is_dir()),
                &right.file_name().to_string_lossy(),
            )
        });
        let mut entries = Vec::with_capacity(children.len());
        for child in children {
            let path = child.path();
            let file_type = child
                .file_type()
                .map_err(|error| WorkspaceError::new(error.to_string()))?;
            entries.push(FileEntry {
                relative_path: path.strip_prefix(root).unwrap_or(&path).to_owned(),
                path,
                kind: if file_type.is_dir() {
                    FileEntryKind::Directory
                } else {
                    FileEntryKind::File
                },
                depth,
            });
        }
        Ok(entries)
    }

    fn create_directory(&self, root: &Path, name: &str) -> Result<(), WorkspaceError> {
        let mut components = Path::new(name).components();
        if !matches!(components.next(), Some(std::path::Component::Normal(_)))
            || components.next().is_some()
        {
            return Err(WorkspaceError::new("フォルダ名が不正です"));
        }
        let root = root
            .canonicalize()
            .map_err(|error| WorkspaceError::new(error.to_string()))?;
        fs::create_dir(root.join(name)).map_err(|error| WorkspaceError::new(error.to_string()))
    }

    fn list_tree(&self, root: &Path) -> Result<Vec<FileEntry>, WorkspaceError> {
        if !root.is_dir() {
            return Err(WorkspaceError::new(format!(
                "Workspaceフォルダーが存在しません: {}",
                root.display()
            )));
        }
        let mut entries = Vec::new();
        collect_tree(root, root, 0, &mut entries)?;
        Ok(entries)
    }
}

fn collect_tree(
    root: &Path,
    directory: &Path,
    depth: usize,
    output: &mut Vec<FileEntry>,
) -> Result<(), WorkspaceError> {
    let read_dir =
        fs::read_dir(directory).map_err(|error| WorkspaceError::new(error.to_string()))?;
    let mut children = read_dir.filter_map(Result::ok).collect::<Vec<_>>();
    children.sort_by(|left, right| {
        compare_tree_entries(
            left.file_type().is_ok_and(|kind| kind.is_dir()),
            &left.file_name().to_string_lossy(),
            right.file_type().is_ok_and(|kind| kind.is_dir()),
            &right.file_name().to_string_lossy(),
        )
    });

    for child in children {
        let path = child.path();
        let file_type = child
            .file_type()
            .map_err(|error| WorkspaceError::new(error.to_string()))?;
        let kind = if file_type.is_dir() {
            FileEntryKind::Directory
        } else {
            FileEntryKind::File
        };
        output.push(FileEntry {
            relative_path: path.strip_prefix(root).unwrap_or(&path).to_owned(),
            path: path.clone(),
            kind,
            depth,
        });
        if file_type.is_dir() && !file_type.is_symlink() {
            collect_tree(root, &path, depth.saturating_add(1), output)?;
        }
    }
    Ok(())
}
