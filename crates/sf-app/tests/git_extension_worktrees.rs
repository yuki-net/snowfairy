//! Git 拡張の Worktree を Desktop の会話・エディタ・Terminal へ接続する部分を、モック状態で
//! 検証する (#577)。
//!
//! 拡張の操作名と payload の解釈は `ext-git-state` の単体テストが、切替・退避・破棄の
//! 不変条件は `sf-workspace` の単体テストが受け持つ。ここは Desktop が実際に使う
//! repository（保存先の実ファイル）と PTY へ、Worktree の作業環境を差し替えた状態を
//! 書き出し、読み直しで復元できることだけを確認する。実拡張のプロセス・DLL は起こさない。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sf_app_persistence::{LocalConversationRepository, LocalWorkspaceStateRepository};
use sf_editor::state::{ConversationSession, EditorSession};
use sf_host::{BackendClient, BackendHost};
use sf_protocol::editor_core::{TaskId, WorkspaceId};
use sf_terminal::state::TerminalSession;
use sf_workspace::client_state::{WorkspaceDialog, WorktreeEnvironments};

struct NoDialog;

impl WorkspaceDialog for NoDialog {
    fn choose_workspace_path(&self) -> Option<PathBuf> {
        None
    }

    fn choose_save_path(&self, _: &str) -> Option<PathBuf> {
        None
    }
}

/// 1 つの Worktree の path を返すだけの薄い port。拡張の dispatch は持たない。
struct StubWorktrees {
    tree: PathBuf,
}

impl WorktreeEnvironments for StubWorktrees {
    fn open_worktree(&self, _: &WorkspaceId, _: &TaskId) -> Result<PathBuf, String> {
        Ok(self.tree.clone())
    }

    fn discard_worktree(&self, _: &WorkspaceId, _: &TaskId) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn worktree_switch_round_trips_through_the_desktop_catalog() {
    let directory = tempfile::tempdir().unwrap();
    let primary = directory.path().join("primary");
    let tree = directory.path().join("topic");
    for root in [&primary, &tree] {
        std::fs::create_dir(root).unwrap();
        std::fs::write(root.join("note.md"), "base").unwrap();
    }
    let primary = primary.canonicalize().unwrap();
    let tree = tree.canonicalize().unwrap();
    let state = tempfile::tempdir().unwrap();

    let host = BackendHost::start().unwrap();
    let mut editor = EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        Arc::new(LocalWorkspaceStateRepository::new(
            state.path().join("session-v1.txt"),
        )),
        host.documents(),
    );
    editor.open_workspace(primary.clone()).unwrap();
    let repository = Arc::new(LocalConversationRepository::new(
        state.path().join("conversations.json"),
    ));
    let mut conversations = ConversationSession::new(repository.clone(), editor.snapshot());
    let port: Arc<dyn WorktreeEnvironments> = Arc::new(StubWorktrees { tree: tree.clone() });
    let tree_id = TaskId::new("task-1");

    editor.open_path(primary.join("note.md")).unwrap();
    editor.replace_range(0..4, "primary draft").unwrap();
    let client: BackendClient = host.clone().into();
    let mut terminals = TerminalSession::new(client.terminals());
    let terminal = terminals.start(&primary, 80, 24).unwrap();
    conversations
        .capture(&mut editor, Default::default(), terminals.terminals())
        .unwrap();

    conversations
        .set_worktree(&mut editor, Some(port.as_ref()), Some(&tree_id))
        .unwrap();
    assert_eq!(editor.workspace_root(), Some(tree.as_path()));
    assert_eq!(
        conversations.active_record().unwrap().parked_sources.len(),
        1,
        "作業環境を Worktree へ移すと、元のソースを退避する"
    );
    assert!(
        conversations.active_record().unwrap().terminals.is_empty(),
        "Worktree へ移ると Terminal はソース側に退避する"
    );
    editor.open_path(tree.join("note.md")).unwrap();
    editor.replace_range(0..4, "tree draft").unwrap();
    conversations
        .capture(&mut editor, Default::default(), &[])
        .unwrap();

    conversations
        .set_worktree(&mut editor, Some(port.as_ref()), None)
        .unwrap();
    assert_eq!(editor.workspace_root(), Some(primary.as_path()));
    assert_eq!(editor.active_text().unwrap(), "primary draft");
    assert_eq!(conversations.active_record().unwrap().terminals.len(), 1);

    // 切替を往復しても、動いている PTY はそのまま入力へ応答する。
    terminals
        .input(
            &terminal,
            if cfg!(windows) {
                "Write-Output ('WORKTREE_' + 'ALIVE')\r"
            } else {
                "printf 'WORKTREE_%s\\n' ALIVE\r"
            },
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        terminals.drain().unwrap();
        if terminals.terminals()[0]
            .screen
            .plain_text()
            .contains("WORKTREE_ALIVE")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Worktree切替後のPTYが入力に応答しません"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    conversations
        .set_worktree(&mut editor, Some(port.as_ref()), Some(&tree_id))
        .unwrap();
    assert_eq!(editor.active_text().unwrap(), "tree draft");

    let reloaded = ConversationSession::new(repository, Default::default());
    assert!(reloaded.load_error().is_none());
    reloaded.restore_active(&mut editor).unwrap();
    assert_eq!(editor.workspace_root(), Some(tree.as_path()));
    assert_eq!(editor.active_text().unwrap(), "tree draft");
    assert_eq!(
        std::fs::read_to_string(primary.join("note.md")).unwrap(),
        "base",
        "draft は保存せず、会話の状態だけを復元する"
    );
}
