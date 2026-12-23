//! Host の FileTree 応答を UI の FileEntry へ変換する純粋ロジック。
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::future::Future;
use std::path::{Path, PathBuf};

use sf_protocol::wire::{FileTreeEntry, FileTreeKind, WorkspaceRelativePath};
use sf_protocol::workspace::{FileEntry, FileEntryKind};

use crate::state::web_replica::ROOT;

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
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::future::Future;

    use futures_util::future::FutureExt;
    use sf_protocol::wire::{FileTreeEntry, FileTreeKind, WorkspaceRelativePath};
    use sf_protocol::workspace::FileEntryKind;

    use super::{TreeLister, collect_children, file_entry};
    use crate::state::web_replica::ROOT;

    /// fake tree は pending を返さないため 1 度の poll で完了する。
    fn block_on<F: Future>(future: F) -> F::Output {
        future
            .now_or_never()
            .expect("fake tree は pending を返さない")
    }

    fn entry(path: &str, kind: FileTreeKind) -> FileTreeEntry {
        FileTreeEntry {
            name: path.rsplit('/').next().unwrap().to_owned(),
            path: WorkspaceRelativePath::parse(path).unwrap(),
            kind,
        }
    }

    /// directory の path -> その直下の一覧（Host が返す順序のまま）を持つ fake。
    struct FakeTree {
        directories: HashMap<String, Vec<FileTreeEntry>>,
        requested: RefCell<Vec<String>>,
    }

    impl FakeTree {
        fn new(directories: &[(&str, Vec<FileTreeEntry>)]) -> Self {
            Self {
                directories: directories
                    .iter()
                    .map(|(key, entries)| (key.to_string(), entries.clone()))
                    .collect(),
                requested: RefCell::new(Vec::new()),
            }
        }
    }

    impl TreeLister for FakeTree {
        async fn list(
            &self,
            directory: Option<WorkspaceRelativePath>,
        ) -> Result<Vec<FileTreeEntry>, String> {
            let key = directory
                .as_ref()
                .map_or_else(String::new, |path| path.as_str().to_owned());
            self.requested.borrow_mut().push(key.clone());
            Ok(self.directories.get(&key).cloned().unwrap_or_default())
        }
    }

    fn relative_paths(entries: &[sf_protocol::workspace::FileEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| entry.relative_path.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn collect_children_fetches_only_the_requested_level() {
        let tree = FakeTree::new(&[
            (
                "",
                vec![
                    entry("A", FileTreeKind::Directory),
                    entry("b", FileTreeKind::File),
                ],
            ),
            (
                "A",
                vec![
                    entry("A/A1", FileTreeKind::Directory),
                    entry("A/a2", FileTreeKind::File),
                ],
            ),
            ("A/A1", vec![entry("A/A1/a3", FileTreeKind::File)]),
        ]);
        // root 直下だけを取得し、子孫は再帰しない。
        let root = block_on(collect_children(&tree, None)).unwrap();
        assert_eq!(relative_paths(&root), ["A", "b"]);
        assert_eq!(
            root.iter().map(|entry| entry.depth).collect::<Vec<_>>(),
            [0, 0]
        );
        assert_eq!(tree.requested.borrow().as_slice(), [""]);
        // 要求した directory の直下だけを取得する。
        let children = block_on(collect_children(
            &tree,
            Some(WorkspaceRelativePath::parse("A").unwrap()),
        ))
        .unwrap();
        assert_eq!(relative_paths(&children), ["A/A1", "A/a2"]);
        assert_eq!(
            children.iter().map(|entry| entry.depth).collect::<Vec<_>>(),
            [1, 1]
        );
        assert_eq!(tree.requested.borrow().as_slice(), ["", "A"]);
        // Web の仮想 root の付与は従来通り。
        assert!(children.iter().all(|entry| entry.path.starts_with(ROOT)));
    }

    #[test]
    fn file_entry_preserves_host_order_and_treats_symlink_as_file() {
        // Host が返した順序を並べ替えずにそのまま使う。
        let entries = [
            entry("b", FileTreeKind::File),
            entry("A", FileTreeKind::Directory),
            entry("link", FileTreeKind::Symlink),
        ];
        let converted: Vec<_> = entries.iter().map(file_entry).collect();
        assert_eq!(relative_paths(&converted), ["b", "A", "link"]);
        let kinds: Vec<FileEntryKind> = converted.iter().map(|entry| entry.kind).collect();
        assert_eq!(
            kinds,
            [
                FileEntryKind::File,
                FileEntryKind::Directory,
                FileEntryKind::File,
            ]
        );
        // depth は relative_path の成分数から決まる。
        let nested = file_entry(&entry("A/A1/a3", FileTreeKind::File));
        assert_eq!(nested.depth, 2);
    }
}
