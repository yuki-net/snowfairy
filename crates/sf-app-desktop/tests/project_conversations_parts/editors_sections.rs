use sf_app_desktop::persistence::{LocalConversationRepository, LocalWorkspaceStateRepository};
use sf_editor::state::{ConversationSession, EditorSession};
use sf_host::BackendHost;
use std::sync::Arc;

use super::support::NoDialog;

#[test]
fn closing_workspace_uses_a_scratch_record_and_keeps_the_conversation_draft() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    std::fs::write(root.join("note.ts"), "base").unwrap();
    let host = BackendHost::start().unwrap();
    let mut editor = EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        Arc::new(LocalWorkspaceStateRepository::new(root.join("editor.json"))),
        host.documents(),
    );
    editor.open_workspace(root.clone()).unwrap();
    let repository = Arc::new(LocalConversationRepository::new(
        root.join("conversations.json"),
    ));
    let mut tasks = ConversationSession::new(repository.clone(), editor.snapshot());
    editor.open_path(root.join("note.ts")).unwrap();
    editor.replace_range(0..4, "draft").unwrap();
    tasks.capture(&mut editor, Default::default(), &[]).unwrap();
    let original = tasks.active_id().clone();
    tasks.close_workspace(&mut editor).unwrap();
    assert!(editor.workspace_root().is_none());
    assert!(tasks.active_record().unwrap().sub_root.is_none());
    tasks.capture(&mut editor, Default::default(), &[]).unwrap();
    tasks.switch(&original, &mut editor).unwrap();
    assert_eq!(editor.active_text().unwrap(), "draft");
    assert!(
        ConversationSession::new(repository, Default::default())
            .load_error()
            .is_none()
    );
}

#[test]
fn reopening_project_restores_inactive_conversation_without_creating_duplicates() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    let other = root.join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(root.join("note.ts"), "original").unwrap();
    let host = BackendHost::start().unwrap();
    let mut editor = EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        Arc::new(LocalWorkspaceStateRepository::new(root.join("editor.txt"))),
        host.documents(),
    );
    editor.open_workspace(root.clone()).unwrap();
    let mut tasks = ConversationSession::new(
        Arc::new(LocalConversationRepository::new(
            root.join("conversations.json"),
        )),
        editor.snapshot(),
    );
    let first = tasks.active_id().clone();
    let project = tasks.projects()[0].id().clone();
    editor.open_path(root.join("note.ts")).unwrap();
    editor.replace_range(0..8, "draft").unwrap();
    tasks.capture(&mut editor, Default::default(), &[]).unwrap();
    tasks.open_project(&mut editor, other).unwrap();
    let count = tasks.records().len();
    tasks.open_project(&mut editor, root.clone()).unwrap();
    assert_eq!(tasks.active_id(), &first);
    assert_eq!(tasks.records().len(), count);
    assert_eq!(editor.active_text().unwrap(), "draft");
    tasks
        .create_conversation(&mut editor, &project, root.clone(), None)
        .unwrap();
    let active = tasks.active_id().clone();
    let before = editor.snapshot();
    assert!(tasks.open_project(&mut editor, root).is_err());
    assert_eq!(tasks.active_id(), &active);
    assert_eq!(tasks.records().len(), count + 1);
    assert_eq!(editor.snapshot(), before);
}
