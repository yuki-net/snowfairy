use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

use sf_protocol::workspace::FileEntryKind;

/// directory（root からの相対パス、root は ""）ごとの子を返すテスト用 repository。
/// 要求した directory を記録し、取得範囲を検証できるようにする。
struct TreeRepository {
    tree: Mutex<HashMap<PathBuf, Vec<(PathBuf, FileEntryKind)>>>,
    requested: Mutex<Vec<Option<PathBuf>>>,
}

impl TreeRepository {
    fn new(tree: HashMap<PathBuf, Vec<(PathBuf, FileEntryKind)>>) -> Self {
        Self {
            tree: Mutex::new(tree),
            requested: Mutex::new(Vec::new()),
        }
    }

    fn requested(&self) -> Vec<Option<PathBuf>> {
        self.requested.lock().unwrap().clone()
    }
}

impl WorkspaceRepository for TreeRepository {
    fn create_directory(&self, _: &Path, _: &str) -> Result<(), WorkspaceError> {
        Err(WorkspaceError::new("Unsupported"))
    }

    fn list_child_entries(
        &self,
        root: &Path,
        directory: Option<&Path>,
    ) -> Result<Vec<FileEntry>, WorkspaceError> {
        self.requested
            .lock()
            .unwrap()
            .push(directory.map(Path::to_owned));
        let prefix = directory.unwrap_or_else(|| Path::new(""));
        let depth = prefix.components().count();
        let children = self
            .tree
            .lock()
            .unwrap()
            .get(prefix)
            .cloned()
            .unwrap_or_default();
        Ok(children
            .into_iter()
            .map(|(relative_path, kind)| FileEntry {
                path: root.join(&relative_path),
                relative_path,
                kind,
                depth,
            })
            .collect())
    }
}

fn tree_session(repository: Arc<TreeRepository>) -> EditorSession {
    EditorSession::new_empty(
        repository,
        Arc::new(FixedDialog {
            workspace: None,
            save: None,
        }),
        Arc::new(MemoryState::default()),
        Arc::new(MemoryDocuments::new(Arc::new(MemoryRepository::default()))),
    )
}

fn folder_tree() -> HashMap<PathBuf, Vec<(PathBuf, FileEntryKind)>> {
    HashMap::from([
        (
            PathBuf::new(),
            vec![
                (PathBuf::from("folder"), FileEntryKind::Directory),
                (PathBuf::from("later.txt"), FileEntryKind::File),
            ],
        ),
        (
            PathBuf::from("folder"),
            (0..600)
                .map(|index| {
                    (
                        PathBuf::from(format!("folder/{index}.txt")),
                        FileEntryKind::File,
                    )
                })
                .collect(),
        ),
    ])
}

fn visible_paths(editor: &EditorSession) -> Vec<PathBuf> {
    editor
        .visible_file_rows()
        .iter()
        .map(|row| row.entry.relative_path.clone())
        .collect()
}

#[test]
fn open_workspace_fetches_only_the_root_level() {
    let repository = Arc::new(TreeRepository::new(folder_tree()));
    let mut editor = tree_session(repository.clone());
    let root = PathBuf::from("workspace");

    editor.open_workspace(root).unwrap();

    assert_eq!(repository.requested(), vec![None]);
    assert_eq!(
        visible_paths(&editor),
        vec![PathBuf::from("folder"), PathBuf::from("later.txt")]
    );
}

#[test]
fn expansion_shows_children_and_collapse_hides_them_without_refetching() {
    let repository = Arc::new(TreeRepository::new(folder_tree()));
    let mut editor = tree_session(repository.clone());
    editor.open_workspace(PathBuf::from("workspace")).unwrap();

    editor.toggle_directory(Path::new("folder")).unwrap();
    assert_eq!(visible_paths(&editor).len(), 602);
    // 展開行は expanded を持つ。
    assert!(
        editor
            .visible_file_rows()
            .iter()
            .find(|row| row.entry.relative_path == Path::new("folder"))
            .is_some_and(|row| row.expanded)
    );

    let requested_before = repository.requested().len();
    editor.toggle_directory(Path::new("folder")).unwrap();
    // 折りたたきは再取得せず、子を隠すだけ。
    assert_eq!(repository.requested().len(), requested_before);
    assert_eq!(
        visible_paths(&editor),
        vec![PathBuf::from("folder"), PathBuf::from("later.txt")]
    );

    // 再展開は取得済みの子を使うため、ここでも取得しない。
    editor.toggle_directory(Path::new("folder")).unwrap();
    assert_eq!(repository.requested().len(), requested_before);
    assert_eq!(visible_paths(&editor).len(), 602);
}

#[test]
fn collapsed_children_do_not_hide_later_siblings() {
    let repository = Arc::new(TreeRepository::new(folder_tree()));
    let mut editor = tree_session(repository);
    editor.open_workspace(PathBuf::from("workspace")).unwrap();

    // folder を展開しない限り、600 件の子は later.txt の表示を妨げない。
    assert_eq!(
        visible_paths(&editor),
        vec![PathBuf::from("folder"), PathBuf::from("later.txt")]
    );
}

#[test]
fn refresh_loaded_directories_refetches_only_loaded_directories() {
    let repository = Arc::new(TreeRepository::new(folder_tree()));
    let mut editor = tree_session(repository.clone());
    editor.open_workspace(PathBuf::from("workspace")).unwrap();
    editor.toggle_directory(Path::new("folder")).unwrap();
    repository.requested.lock().unwrap().clear();

    editor.refresh_loaded_directories().unwrap();

    // root と、子を持つ folder だけを取り直す。
    assert_eq!(
        repository.requested(),
        vec![None, Some(PathBuf::from("folder"))]
    );
}

#[test]
fn refresh_loaded_directories_refetches_expanded_empty_directories_only() {
    let repository = Arc::new(TreeRepository::new(HashMap::from([
        (
            PathBuf::new(),
            vec![
                (PathBuf::from("empty"), FileEntryKind::Directory),
                (PathBuf::from("collapsed"), FileEntryKind::Directory),
            ],
        ),
        (PathBuf::from("empty"), Vec::new()),
        (PathBuf::from("collapsed"), Vec::new()),
    ])));
    let mut editor = tree_session(repository.clone());
    editor.open_workspace(PathBuf::from("workspace")).unwrap();
    editor.toggle_directory(Path::new("empty")).unwrap();
    repository.requested.lock().unwrap().clear();
    {
        let mut tree = repository.tree.lock().unwrap();
        tree.insert(
            PathBuf::from("empty"),
            vec![(PathBuf::from("empty/new.txt"), FileEntryKind::File)],
        );
        tree.insert(
            PathBuf::from("collapsed"),
            vec![(PathBuf::from("collapsed/new.txt"), FileEntryKind::File)],
        );
    }

    editor.refresh_loaded_directories().unwrap();

    assert_eq!(
        repository.requested(),
        vec![None, Some(PathBuf::from("empty"))]
    );
    assert_eq!(
        visible_paths(&editor),
        vec![
            PathBuf::from("empty"),
            PathBuf::from("empty/new.txt"),
            PathBuf::from("collapsed"),
        ]
    );
}

#[test]
fn close_workspace_clears_the_expansion_state() {
    let repository = Arc::new(TreeRepository::new(folder_tree()));
    let mut editor = tree_session(repository);
    editor.open_workspace(PathBuf::from("workspace")).unwrap();
    editor.toggle_directory(Path::new("folder")).unwrap();

    editor.close_workspace().unwrap();

    assert!(editor.visible_file_rows().is_empty());
}
