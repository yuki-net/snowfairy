//! Worktree の作業環境切替と破棄の順序。
//!
//! 拡張が提供する `WorktreeEnvironments` は、ここでは path を返すだけの stub に置き換える。
//! 検証対象は会話状態の不変条件（退避・復元・保存の順序）で、Git の解釈は拡張側の
//! 単体テストが受け持つ。

use std::sync::atomic::{AtomicBool, Ordering};

use protocol_types::editor_core::{ConversationId, ProjectId, TaskId};

use super::*;

/// Worktree ID から path を返すだけの薄い port。
struct StubWorktrees {
    roots: Vec<(TaskId, PathBuf)>,
    discarded: Mutex<Vec<TaskId>>,
    refusal: Mutex<Option<String>>,
}

impl StubWorktrees {
    fn new(roots: Vec<(TaskId, PathBuf)>) -> Self {
        Self {
            roots,
            discarded: Mutex::new(Vec::new()),
            refusal: Mutex::new(None),
        }
    }

    fn refuse(&self, reason: &str) {
        *self.refusal.lock().unwrap() = Some(reason.to_owned());
    }

    fn discarded(&self) -> Vec<TaskId> {
        self.discarded.lock().unwrap().clone()
    }
}

impl WorktreeEnvironments for StubWorktrees {
    fn open_worktree(&self, _: &WorkspaceId, worktree: &TaskId) -> Result<PathBuf, String> {
        self.roots
            .iter()
            .find(|(id, _)| id == worktree)
            .map(|(_, path)| path.clone())
            .ok_or_else(|| "Worktreeがありません".to_owned())
    }

    fn discard_worktree(&self, _: &WorkspaceId, worktree: &TaskId) -> Result<(), String> {
        if let Some(reason) = self.refusal.lock().unwrap().clone() {
            return Err(reason);
        }
        self.discarded.lock().unwrap().push(worktree.clone());
        Ok(())
    }
}

/// 保存だけを失敗させられる Repository。
#[derive(Default)]
struct SwitchableStore {
    inner: MemoryConversationState,
    fail: AtomicBool,
}

impl ConversationRepository for SwitchableStore {
    fn load(&self) -> Result<ConversationState, WorkspaceError> {
        self.inner.load()
    }

    fn save(
        &self,
        expected: &ConversationState,
        projects: &[Project],
        records: &[ConversationRecord],
        active: &ConversationId,
    ) -> Result<(), WorkspaceError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(WorkspaceError::new("injected save failure"));
        }
        self.inner.save(expected, projects, records, active)
    }
}

struct Fixture {
    editor: EditorSession,
    conversations: ConversationSession,
    store: Arc<SwitchableStore>,
    worktrees: Arc<StubWorktrees>,
    root: PathBuf,
    /// 元ソース自身を指す Worktree ID。拡張は作業ディレクトリとして元ソースの root も返す。
    source: TaskId,
    tree: TaskId,
    tree_root: PathBuf,
}

/// root で作業している会話と、その root から切れる Worktree 1 つを用意する。
fn fixture() -> Fixture {
    let repository = Arc::new(MemoryRepository::default());
    let root = PathBuf::from("repo");
    let source = TaskId::new("source-1");
    let tree = TaskId::new("task-1");
    let tree_root = root.join("topic");
    insert_file(&repository, root.join("note.md"), "base");
    insert_file(&repository, tree_root.join("note.md"), "base");
    let mut editor = session(repository, Arc::new(MemoryState::default()));
    editor.open_workspace(root.clone()).unwrap();
    let store = Arc::new(SwitchableStore::default());
    let conversations = ConversationSession::new(store.clone(), editor.snapshot());
    let worktrees = Arc::new(StubWorktrees::new(vec![
        (source.clone(), root.clone()),
        (tree.clone(), tree_root.clone()),
    ]));
    Fixture {
        editor,
        conversations,
        store,
        worktrees,
        root,
        source,
        tree,
        tree_root,
    }
}

#[test]
fn worktree_switch_keeps_source_drafts_and_terminals() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let editor = &mut fixture.editor;
    let conversations = &mut fixture.conversations;

    editor.open_path(fixture.root.join("note.md")).unwrap();
    editor.replace_range(0..4, "primary draft").unwrap();
    let primary_document = editor.active_document_id().cloned();
    let mut terminals = TerminalSession::new(Arc::new(ScriptedTerminalBackend {
        events: Mutex::new(Vec::new()),
    }));
    terminals.start(&fixture.root, 80, 24).unwrap();
    conversations
        .capture(editor, Default::default(), terminals.terminals())
        .unwrap();

    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    assert_eq!(editor.workspace_root(), Some(fixture.tree_root.as_path()));
    assert_eq!(
        conversations.active_record().unwrap().parked_sources.len(),
        1
    );
    assert!(
        conversations.active_record().unwrap().terminals.is_empty(),
        "Worktree へ移ると Terminal はソース側に退避する"
    );

    editor.open_path(fixture.tree_root.join("note.md")).unwrap();
    editor.replace_range(0..4, "tree draft").unwrap();
    let tree_document = editor.active_document_id().cloned();
    conversations
        .capture(editor, Default::default(), &[])
        .unwrap();

    conversations
        .set_worktree(editor, Some(port.as_ref()), None)
        .unwrap();
    assert_eq!(editor.workspace_root(), Some(fixture.root.as_path()));
    assert_eq!(editor.active_document_id(), primary_document.as_ref());
    assert_eq!(editor.active_text().unwrap(), "primary draft");
    assert_eq!(conversations.active_record().unwrap().terminals.len(), 1);

    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    assert_eq!(editor.active_document_id(), tree_document.as_ref());
    assert_eq!(editor.active_text().unwrap(), "tree draft");

    let reloaded = ConversationSession::new(fixture.store.clone(), Default::default());
    assert!(reloaded.load_error().is_none());
    reloaded.restore_active(&mut fixture.editor).unwrap();
    assert_eq!(fixture.editor.active_text().unwrap(), "tree draft");
}

#[test]
fn worktree_switch_back_by_source_id_restores_the_source() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let editor = &mut fixture.editor;
    let conversations = &mut fixture.conversations;
    editor.open_path(fixture.root.join("note.md")).unwrap();
    editor.replace_range(0..4, "primary draft").unwrap();
    conversations
        .capture(editor, Default::default(), &[])
        .unwrap();
    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    assert_eq!(editor.workspace_root(), Some(fixture.tree_root.as_path()));

    // 元ソースの ID を選ぶ経路でも、退避した draft ごと元ソースへ戻る。
    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.source))
        .unwrap();
    assert_eq!(editor.workspace_root(), Some(fixture.root.as_path()));
    assert_eq!(editor.active_text().unwrap(), "primary draft");
}

#[test]
fn discard_worktree_persists_the_catalog_before_releasing_the_environment() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let editor = &mut fixture.editor;
    let conversations = &mut fixture.conversations;
    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    conversations
        .set_worktree(editor, Some(port.as_ref()), None)
        .unwrap();
    assert_eq!(
        conversations.active_record().unwrap().parked_sources.len(),
        1
    );

    fixture.store.fail.store(true, Ordering::SeqCst);
    assert!(
        conversations
            .discard_worktree(editor, Some(port.as_ref()), &fixture.tree)
            .is_err(),
        "保存に失敗したら破棄へ進まない"
    );
    assert!(fixture.worktrees.discarded().is_empty());
    assert_eq!(
        conversations.active_record().unwrap().parked_sources.len(),
        1
    );

    fixture.store.fail.store(false, Ordering::SeqCst);
    conversations
        .discard_worktree(editor, Some(port.as_ref()), &fixture.tree)
        .unwrap();
    assert_eq!(fixture.worktrees.discarded(), vec![fixture.tree.clone()]);
    assert!(
        conversations
            .active_record()
            .unwrap()
            .parked_sources
            .is_empty()
    );
    let reloaded = ConversationSession::new(fixture.store.clone(), Default::default());
    assert!(reloaded.load_error().is_none());
    assert!(reloaded.active_record().unwrap().parked_sources.is_empty());
}

#[test]
fn discard_worktree_restores_the_catalog_when_the_environment_refuses() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let editor = &mut fixture.editor;
    let conversations = &mut fixture.conversations;
    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    conversations
        .set_worktree(editor, Some(port.as_ref()), None)
        .unwrap();
    fixture
        .worktrees
        .refuse("Worktreeに未追跡のファイルがあります");

    let error = conversations
        .discard_worktree(editor, Some(port.as_ref()), &fixture.tree)
        .unwrap_err();
    assert_eq!(error.to_string(), "Worktreeに未追跡のファイルがあります");
    assert_eq!(
        conversations.active_record().unwrap().parked_sources.len(),
        1,
        "環境が拒否したら退避状態を戻す"
    );
    let reloaded = ConversationSession::new(fixture.store.clone(), Default::default());
    assert_eq!(
        reloaded.active_record().unwrap().parked_sources.len(),
        1,
        "復元も保存済みの状態へ戻す"
    );
}

#[test]
fn discard_worktree_is_refused_while_a_conversation_keeps_the_worktree() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let editor = &mut fixture.editor;
    let conversations = &mut fixture.conversations;
    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    editor.open_path(fixture.tree_root.join("note.md")).unwrap();
    editor.replace_range(0..4, "tree draft").unwrap();
    conversations
        .capture(editor, Default::default(), &[])
        .unwrap();

    let error = conversations
        .discard_worktree(editor, Some(port.as_ref()), &fixture.tree)
        .unwrap_err();
    assert!(
        error.to_string().contains("Worktreeは削除できません"),
        "{error}"
    );
    assert!(fixture.worktrees.discarded().is_empty());
}

#[test]
fn discard_worktree_protects_a_parked_source_draft() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let editor = &mut fixture.editor;
    let conversations = &mut fixture.conversations;
    conversations
        .set_worktree(editor, Some(port.as_ref()), Some(&fixture.tree))
        .unwrap();
    editor.open_path(fixture.tree_root.join("note.md")).unwrap();
    editor.replace_range(0..4, "tree draft").unwrap();
    conversations
        .capture(editor, Default::default(), &[])
        .unwrap();
    conversations
        .set_worktree(editor, Some(port.as_ref()), None)
        .unwrap();
    let saved = conversations.active_record().unwrap().clone();

    // Worktree を退避したままでも、退避側の draft は破棄で失わせない。
    let error = conversations
        .discard_worktree(editor, Some(port.as_ref()), &fixture.tree)
        .unwrap_err();
    assert!(
        error.to_string().contains("作業状態を保持しています"),
        "{error}"
    );
    assert!(fixture.worktrees.discarded().is_empty());
    assert_eq!(conversations.active_record(), Some(&saved));
}

#[test]
fn set_worktree_refuses_the_root_the_other_source_uses() {
    let mut fixture = fixture();
    let port: Arc<dyn WorktreeEnvironments> = fixture.worktrees.clone();
    let id = ConversationId::new("conversation-1");
    let sub = fixture.tree_root.clone();
    *fixture.store.inner.0.lock().unwrap() = (
        vec![Project::new(
            ProjectId::new("project-1"),
            fixture.root.clone(),
        )],
        vec![ConversationRecord {
            id: id.clone(),
            title: "Conversation 1".to_owned(),
            workspace: fixture.editor.snapshot(),
            view: Default::default(),
            terminals: Vec::new(),
            sub_root: Some(sub.clone()),
            active_worktree: None,
            source_role: SourceRole::Primary,
            other_workspace: Some(WorkspaceViewState {
                root: Some(sub),
                ..Default::default()
            }),
            other_terminals: Vec::new(),
            parked_sources: Vec::new(),
        }],
        Some(id),
    );
    let mut conversations = ConversationSession::new(fixture.store.clone(), Default::default());
    assert!(conversations.load_error().is_none());

    let error = conversations
        .set_worktree(
            &mut fixture.editor,
            Some(port.as_ref()),
            Some(&fixture.tree),
        )
        .unwrap_err();
    assert_eq!(error.to_string(), "PrimaryとSubは同じ環境を選択できません");
}
