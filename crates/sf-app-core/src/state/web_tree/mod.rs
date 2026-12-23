//! Host の FileTree 応答の変換と、ローカル複製への反映。
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::{
    cell::RefCell,
    future::Future,
    path::{Path, PathBuf},
    rc::Rc,
};

use sf_protocol::wire::{FileTreeEntry, FileTreeKind, WorkspaceRelativePath};
use sf_protocol::workspace::{FileEntry, FileEntryKind, merge_root_children, merge_tree_children};

use crate::state::web_replica::{ROOT, Replica};

/// directory 直下の一覧を取得する境界。実接続は Web transport、test は fake tree が実装する。
pub(crate) trait TreeLister {
    fn list(
        &self,
        directory: Option<WorkspaceRelativePath>,
    ) -> impl Future<Output = Result<Vec<FileTreeEntry>, String>>;
}

/// directory 直下の 1 階層だけを取得して FileEntry へ変換する。子孫は再帰しない。
/// 並びは Host が返した順序（compare_tree_entries）のまま使い、Web 側では並べ替えない。
pub(crate) async fn collect_children<L: TreeLister>(
    lister: &L,
    directory: Option<WorkspaceRelativePath>,
) -> Result<Vec<FileEntry>, String> {
    Ok(lister
        .list(directory)
        .await?
        .iter()
        .map(file_entry)
        .collect())
}

pub(crate) async fn reload_loaded_tree<L: TreeLister>(
    lister: &L,
    replica: &Rc<RefCell<Replica>>,
    warn: impl Fn(&str),
) -> bool {
    let workspace = replica.borrow().workspace.clone();
    let loaded = replica.borrow().loaded_directories.clone();
    let root_children = match collect_children(lister, None).await {
        Ok(children) => children,
        Err(error) => {
            warn(&format!("Host同期: root の再取得に失敗しました: {error}"));
            return false;
        }
    };
    if replica.borrow().workspace != workspace {
        return false;
    }
    merge_root_children(&mut replica.borrow_mut().entries, root_children);
    let mut directories = loaded.into_iter().collect::<Vec<_>>();
    directories.sort_by_key(|path| path.components().count());
    for directory in directories {
        let Ok(relative) = WorkspaceRelativePath::from_path(&directory) else {
            replica.borrow_mut().loaded_directories.remove(&directory);
            continue;
        };
        let result = collect_children(lister, Some(relative)).await;
        if replica.borrow().workspace != workspace {
            return false;
        }
        match result {
            Ok(children) => {
                let mut replica = replica.borrow_mut();
                if has_directory(&replica.entries, &directory) {
                    merge_tree_children(&mut replica.entries, &directory, children);
                }
            }
            Err(error) => {
                warn(&format!(
                    "Host同期: {} の再取得に失敗しました: {error}",
                    directory.display()
                ));
            }
        }
    }
    let mut replica = replica.borrow_mut();
    let Replica {
        entries,
        loaded_directories,
        ..
    } = &mut *replica;
    loaded_directories.retain(|directory| has_directory(entries, directory));
    true
}

fn has_directory(entries: &[FileEntry], directory: &Path) -> bool {
    entries
        .iter()
        .any(|entry| entry.relative_path == directory && entry.kind == FileEntryKind::Directory)
}

/// wire の 1 件を UI の FileEntry へ変換する。Symlink は Desktop と同じく File として扱う。
pub(crate) fn file_entry(entry: &FileTreeEntry) -> FileEntry {
    let relative = PathBuf::from(entry.path.as_str());
    let is_directory = entry.kind == FileTreeKind::Directory;
    FileEntry {
        path: Path::new(ROOT).join(&relative),
        depth: relative.components().count().saturating_sub(1),
        relative_path: relative,
        kind: if is_directory {
            FileEntryKind::Directory
        } else {
            FileEntryKind::File
        },
    }
}

#[cfg(test)]
mod tests;
