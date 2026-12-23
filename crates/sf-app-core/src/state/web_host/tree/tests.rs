use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use futures_util::future::FutureExt;
use sf_protocol::ids::WorkspaceId;
use sf_protocol::wire::{FileTreeEntry, FileTreeKind, WorkspaceRelativePath};
use sf_protocol::workspace::{FileEntry, FileEntryKind};

use super::{TreeLister, collect_children, file_entry, reload_loaded_tree};
use crate::state::web_replica::{ROOT, Replica};

/// pending を設定していない fake tree は 1 度の poll で完了する。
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
    failures: RefCell<HashSet<String>>,
    pending_root: Cell<bool>,
}

impl FakeTree {
    fn new(directories: &[(&str, Vec<FileTreeEntry>)]) -> Self {
        Self {
            directories: directories
                .iter()
                .map(|(key, entries)| (key.to_string(), entries.clone()))
                .collect(),
            requested: RefCell::new(Vec::new()),
            failures: RefCell::new(HashSet::new()),
            pending_root: Cell::new(false),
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
        if key.is_empty() && self.pending_root.replace(false) {
            let mut pending = true;
            std::future::poll_fn(move |context| {
                if pending {
                    pending = false;
                    context.waker().wake_by_ref();
                    Poll::Pending
                } else {
                    Poll::Ready(())
                }
            })
            .await;
        }
        if self.failures.borrow().contains(&key) {
            return Err(format!("{key} の取得に失敗"));
        }
        Ok(self.directories.get(&key).cloned().unwrap_or_default())
    }
}

fn replica_with_loaded(entries: Vec<FileTreeEntry>, loaded: &[&str]) -> Rc<RefCell<Replica>> {
    let entries = entries.iter().map(file_entry).collect();
    let mut replica = Replica::new(WorkspaceId::new("workspace"), entries, None);
    replica.loaded_directories = loaded.iter().map(|path| PathBuf::from(*path)).collect();
    Rc::new(RefCell::new(replica))
}

fn relative_paths(entries: &[FileEntry]) -> Vec<String> {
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
fn reload_keeps_a_failed_directory_loaded_for_retry() {
    let tree = FakeTree::new(&[
        ("", vec![entry("A", FileTreeKind::Directory)]),
        ("A", vec![entry("A/new.txt", FileTreeKind::File)]),
    ]);
    let replica = replica_with_loaded(
        vec![
            entry("A", FileTreeKind::Directory),
            entry("A/old.txt", FileTreeKind::File),
        ],
        &["A"],
    );
    tree.failures.borrow_mut().insert("A".to_owned());

    assert!(block_on(reload_loaded_tree(&tree, &replica, |_| {})));
    {
        let state = replica.borrow();
        assert!(state.loaded_directories.contains(&PathBuf::from("A")));
        assert_eq!(relative_paths(&state.entries), ["A", "A/old.txt"]);
    }

    tree.failures.borrow_mut().clear();
    assert!(block_on(reload_loaded_tree(&tree, &replica, |_| {})));

    assert_eq!(
        relative_paths(&replica.borrow().entries),
        ["A", "A/new.txt"]
    );
    assert_eq!(tree.requested.borrow().as_slice(), ["", "A", "", "A"]);
}

#[test]
fn reload_preserves_directories_loaded_while_waiting() {
    let tree = FakeTree::new(&[
        (
            "",
            vec![
                entry("A", FileTreeKind::Directory),
                entry("B", FileTreeKind::Directory),
            ],
        ),
        ("A", vec![entry("A/new.txt", FileTreeKind::File)]),
    ]);
    tree.pending_root.set(true);
    let replica = replica_with_loaded(
        vec![
            entry("A", FileTreeKind::Directory),
            entry("B", FileTreeKind::Directory),
        ],
        &["A"],
    );
    let mut context = Context::from_waker(Waker::noop());
    let mut reload = std::pin::pin!(reload_loaded_tree(&tree, &replica, |_| {}));

    assert!(reload.as_mut().poll(&mut context).is_pending());
    replica
        .borrow_mut()
        .loaded_directories
        .insert(PathBuf::from("B"));
    assert!(matches!(
        reload.as_mut().poll(&mut context),
        Poll::Ready(true)
    ));

    let state = replica.borrow();
    assert!(state.loaded_directories.contains(&PathBuf::from("A")));
    assert!(state.loaded_directories.contains(&PathBuf::from("B")));
    assert_eq!(relative_paths(&state.entries), ["A", "A/new.txt", "B"]);
    assert_eq!(tree.requested.borrow().as_slice(), ["", "A"]);
}

#[test]
fn reload_prunes_loaded_directories_removed_from_the_tree() {
    let tree = FakeTree::new(&[("", Vec::new())]);
    let replica = replica_with_loaded(
        vec![
            entry("gone", FileTreeKind::Directory),
            entry("gone/old.txt", FileTreeKind::File),
        ],
        &["gone"],
    );

    assert!(block_on(reload_loaded_tree(&tree, &replica, |_| {})));

    let state = replica.borrow();
    assert!(state.loaded_directories.is_empty());
    assert!(state.entries.is_empty());
    assert_eq!(tree.requested.borrow().as_slice(), ["", "gone"]);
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
