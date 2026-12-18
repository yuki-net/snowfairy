use super::*;

#[test]
fn conversations_switch_independent_workspace_snapshots() {
    let repository = Arc::new(MemoryRepository::default());
    let root = PathBuf::from("repo");
    let first_path = root.join("first.md");
    let second_path = root.join("second.md");
    insert_file(&repository, first_path.clone(), "first");
    insert_file(&repository, second_path.clone(), "second");
    let mut editor = session(repository, Arc::new(MemoryState::default()));
    editor.open_workspace(root).unwrap();
    editor.open_path(first_path).unwrap();

    let store = Arc::new(MemoryConversationState::default());
    let mut conversations = ConversationSession::new(store.clone(), editor.snapshot());
    let first = conversations.active_id().clone();
    conversations
        .capture(&mut editor, ConversationViewState::default(), &[])
        .unwrap();
    let second = conversations
        .create(
            &mut editor,
            ConversationViewState {
                show_panel_controls: false,
                ..ConversationViewState::default()
            },
        )
        .unwrap();
    editor.open_path(second_path).unwrap();
    conversations
        .capture(&mut editor, conversations.active_view(), &[])
        .unwrap();

    let first_view = conversations.switch(&first, &mut editor).unwrap();
    assert!(first_view.show_panel_controls);
    assert_eq!(editor.tabs().len(), 1);
    assert_eq!(editor.display_name(), "first.md");

    let second_view = conversations.switch(&second, &mut editor).unwrap();
    assert!(!second_view.show_panel_controls);
    assert_eq!(editor.tabs().len(), 2);
    assert_eq!(editor.display_name(), "second.md");

    let persisted = store.load().unwrap();
    assert_eq!(persisted.1.len(), 2);
    assert_eq!(persisted.2, Some(second));
}

#[test]
fn conversation_session_forwards_workspace_changes_to_the_repository() {
    let repository = Arc::new(MemoryRepository::default());
    let editor = session(repository, Arc::new(MemoryState::default()));
    let store = Arc::new(WorkspaceRecordingConversationState::default());
    let conversations = ConversationSession::new(store.clone(), editor.snapshot());

    let workspace = WorkspaceId::new("workspace-1");
    conversations.set_workspace(Some(&workspace));
    conversations.set_workspace(None);

    assert_eq!(
        store.workspaces.lock().unwrap().as_slice(),
        &[Some(workspace), None],
        "Session は受けた Workspace をそのまま Repository へ委譲する"
    );
}
