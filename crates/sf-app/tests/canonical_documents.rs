use sf_host::BackendHost;

#[test]
fn relative_file_requests_follow_the_current_root_and_reject_a_stale_source() {
    use std::sync::Arc;
    let directory = tempfile::tempdir().unwrap();
    let primary = directory.path().join("primary");
    let sub = directory.path().join("sub");
    std::fs::create_dir(&primary).unwrap();
    std::fs::create_dir(&sub).unwrap();
    let primary = primary.canonicalize().unwrap();
    let sub = sub.canonicalize().unwrap();
    let host = BackendHost::start().unwrap();
    let mut editor = sf_editor::state::EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        Arc::new(ViewStore::default()),
        host.documents(),
    );
    editor.open_workspace(primary.clone()).unwrap();
    assert_eq!(
        editor.workspace_path(&primary, "note.ts").unwrap(),
        primary.join("note.ts")
    );
    editor.open_workspace(sub.clone()).unwrap();
    assert!(editor.workspace_path(&primary, "note.ts").is_err());
    assert!(editor.workspace_path(&sub, "../note.ts").is_err());
    assert!(editor.workspace_path(&sub, "").is_err());
    let target = editor.workspace_path(&sub, "note.ts").unwrap();
    editor.new_document();
    editor.replace_range(0..0, "sub draft").unwrap();
    editor.save_document_to(target.clone()).unwrap();
    assert_eq!(std::fs::read_to_string(target).unwrap(), "sub draft");
    assert!(!primary.join("note.ts").exists());
}

#[test]
fn deleted_workspace_keeps_recovered_drafts_in_an_untitled_document() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("deleted.md");
    let snapshot = sf_workspace::client_state::WorkspaceViewState {
        root: Some(root.path().to_owned()),
        open_documents: vec![sf_workspace::client_state::DocumentViewState {
            path,
            draft_content: Some("unsaved workspace draft 😀".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let retained_root = root.path().to_owned();
    root.close().unwrap();
    let host = BackendHost::start().unwrap();
    let store = std::sync::Arc::new(ViewStore::default());
    let mut editor = sf_editor::state::EditorSession::new_empty(
        host.workspaces(),
        std::sync::Arc::new(NoDialog),
        store.clone(),
        host.documents(),
    );
    editor.restore_snapshot(snapshot).unwrap();
    assert_eq!(editor.active_text().unwrap(), "unsaved workspace draft 😀");
    assert!(editor.workspace_root().is_none());
    assert!(editor.active_path().is_none());
    assert!(editor.is_dirty());
    assert!(editor.restore_warning().is_some());
    editor.update_active_view(0..0, 0, 0.0, 0.0);
    let saved = sf_workspace::client_state::WorkspaceStateRepository::load(&*store)
        .unwrap()
        .unwrap();
    assert_eq!(saved.root, Some(retained_root));
    assert_eq!(
        saved.open_documents[0].draft_content.as_deref(),
        Some("unsaved workspace draft 😀")
    );
    editor.restore_snapshot(saved).unwrap();
    assert_eq!(editor.active_text().unwrap(), "unsaved workspace draft 😀");
}

#[test]
fn restoring_an_older_draft_keeps_both_live_host_content_and_backup() {
    use sf_editor::state::EditorSession;
    use sf_workspace::client_state::WorkspaceStateRepository;
    use std::sync::Arc;
    let root = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let store = Arc::new(ViewStore::default());
    let mut editor = EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        store.clone(),
        host.documents(),
    );
    editor.open_workspace(root.path().to_owned()).unwrap();
    editor.new_document();
    editor.replace_range(0..0, "保存前の入力").unwrap();
    let snapshot = editor.snapshot();
    let canonical_id = editor.active_document_id().unwrap().clone();
    editor
        .replace_range(0.."保存前の入力".chars().count(), "Hostの新しい内容")
        .unwrap();
    editor.restore_snapshot(snapshot).unwrap();
    assert_eq!(editor.active_document_id(), Some(&canonical_id));
    assert_eq!(editor.active_text().unwrap(), "Hostの新しい内容");
    let backup = editor
        .tabs()
        .into_iter()
        .find(|tab| tab.id != canonical_id)
        .unwrap();
    assert!(editor.activate_document(&backup.id));
    assert_eq!(editor.active_text().unwrap(), "保存前の入力");
    editor.update_active_view(0..0, 0, 0.0, 0.0);
    let saved = store.load().unwrap().unwrap();
    assert!(
        saved
            .open_documents
            .iter()
            .any(|view| view.draft_content.as_deref() == Some("保存前の入力"))
    );
    assert!(
        saved
            .open_documents
            .iter()
            .any(|view| view.draft_content.as_deref() == Some("Hostの新しい内容"))
    );
}

#[test]
fn shared_workbench_document_view_restores_another_client_without_losing_edits() {
    use sf_editor::state::EditorSession;
    use sf_workspace::client_state::{ConversationViewState, WorkbenchSync, WorkbenchSyncResult};
    use std::sync::Arc;
    let root = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let make_editor = || {
        EditorSession::new_empty(
            host.workspaces(),
            Arc::new(NoDialog),
            Arc::new(ViewStore::default()),
            host.documents(),
        )
    };
    let mut first = make_editor();
    first.open_workspace(root.path().to_owned()).unwrap();
    first.new_document();
    first.replace_range(0..0, "未保存の入力").unwrap();
    let id = first.active_document_id().unwrap().clone();
    let workspace = first.workspace_id().unwrap().clone();
    let portable = first.snapshot().to_shared(workspace.clone()).unwrap();
    let connection = sf_host::BackendClient::from(host.clone()).workbench();
    let mut writer = WorkbenchSync::new(connection.clone());
    writer.open(workspace.clone()).unwrap();
    assert!(matches!(
        writer
            .save(ConversationViewState {
                workspace: Some(portable),
                ..Default::default()
            })
            .unwrap(),
        WorkbenchSyncResult::Updated(_)
    ));
    let mut reader = WorkbenchSync::new(connection);
    let shared = reader
        .open(workspace.clone())
        .unwrap()
        .view
        .unwrap()
        .workspace
        .unwrap();
    let local = sf_workspace::client_state::WorkspaceViewState::from_shared(
        &shared,
        &workspace,
        root.path().to_owned(),
    )
    .unwrap();
    let mut second = make_editor();
    second.restore_snapshot(local).unwrap();
    assert_eq!(second.active_document_id(), Some(&id));
    assert_eq!(second.active_text().unwrap(), "未保存の入力");
    let end = "未保存の入力".chars().count();
    second.replace_range(end..end, "・続き").unwrap();
    first.poll_external_changes();
    assert_eq!(first.active_text().unwrap(), "未保存の入力・続き");
}

#[derive(Default)]
struct ViewStore(std::sync::Mutex<Option<sf_workspace::client_state::WorkspaceViewState>>);

impl sf_workspace::client_state::WorkspaceStateRepository for ViewStore {
    fn load(
        &self,
    ) -> Result<
        Option<sf_workspace::client_state::WorkspaceViewState>,
        sf_protocol::workspace::WorkspaceError,
    > {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(
        &self,
        snapshot: &sf_workspace::client_state::WorkspaceViewState,
    ) -> Result<(), sf_protocol::workspace::WorkspaceError> {
        *self.0.lock().unwrap() = Some(snapshot.clone());
        Ok(())
    }
}

struct NoDialog;

impl sf_workspace::client_state::WorkspaceDialog for NoDialog {
    fn choose_workspace_path(&self) -> Option<std::path::PathBuf> {
        None
    }
    fn choose_save_path(&self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
}

#[path = "canonical_documents_part/mod.rs"]
mod canonical_documents_part;
