use super::*;

#[test]
fn group_close_refreshes_the_other_attachment_after_shared_save_or_discard() {
    use sf_app_core::client_state::DocumentCloseDisposition as Close;
    use sf_editor::state::EditorSession;
    for save in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("shared-close.md");
        std::fs::write(&path, "base").unwrap();
        let host = BackendHost::start().unwrap();
        let make_editor = || {
            EditorSession::new_empty(
                host.workspaces(),
                std::sync::Arc::new(NoDialog),
                std::sync::Arc::new(ViewStore::default()),
                host.documents(),
            )
        };
        let mut first = make_editor();
        let mut second = make_editor();
        first.open_workspace(root.path().to_owned()).unwrap();
        second.open_workspace(root.path().to_owned()).unwrap();
        first.open_path(path.clone()).unwrap();
        second.open_path(path.clone()).unwrap();
        let id = first.active_document_id().unwrap().clone();
        assert_eq!(second.active_document_id(), Some(&id));
        first.replace_range(0..4, "draft").unwrap();
        second.poll_external_changes();
        assert!(second.is_dirty());
        let revision = first.active_revision();
        if save {
            first.save_document().unwrap();
        }
        first
            .close_documents(&[(
                id.clone(),
                if save {
                    Close::PreserveChanges
                } else {
                    Close::DiscardChanges
                },
                revision,
            )])
            .unwrap();
        // 第二のWindowのcacheはdirtyのままでも、保存・破棄後の正本を検証して閉じる。
        assert!(second.is_dirty());
        let current = second.document_connection().attach(&id).unwrap();
        assert!(!current.document.is_dirty());
        second
            .close_documents(&[(
                id.clone(),
                Close::PreserveChanges,
                current.document.revision(),
            )])
            .unwrap();
        assert!(first.tabs().is_empty());
        assert!(second.tabs().is_empty());
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            if save { "draft" } else { "base" }
        );
    }
}

#[test]
fn desktop_sessions_share_runtime_resources_across_close_restore_and_workspace_switches() {
    let root = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let path = root.path().join("shared.md");
    std::fs::write(&path, "base").unwrap();
    let host = BackendHost::start().unwrap();
    let documents = host.documents();
    let make_editor = || {
        sf_editor::state::EditorSession::new_empty(
            host.workspaces(),
            std::sync::Arc::new(NoDialog),
            std::sync::Arc::new(ViewStore::default()),
            documents.clone(),
        )
    };
    let mut first = make_editor();
    let mut second = make_editor();
    first.open_workspace(root.path().to_owned()).unwrap();
    second.open_workspace(root.path().to_owned()).unwrap();
    first.open_path(path.clone()).unwrap();
    second.open_path(path.clone()).unwrap();
    let id = first.active_document_id().unwrap().clone();
    assert_eq!(second.active_document_id(), Some(&id));
    first.replace_range(0..4, "first draft").unwrap();
    let old_view = first.snapshot();
    second.poll_external_changes();
    second.replace_range(0..11, "newer remote draft").unwrap();
    first.restore_snapshot(old_view.clone()).unwrap();
    assert_eq!(first.active_text().unwrap(), "newer remote draft");
    first.document_connection().close(&id).unwrap();
    drop(first);
    second.replace_range(0..18, "still attached").unwrap();
    second.open_workspace(other.path().to_owned()).unwrap();
    second.restore_snapshot(old_view).unwrap();
    assert_eq!(second.active_document_id(), Some(&id));
    assert_eq!(second.active_text().unwrap(), "still attached");
    assert!(second.undo());
    assert_eq!(second.active_text().unwrap(), "newer remote draft");
    assert!(second.redo());
    second.save_document().unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "still attached");
    drop(second);
    let reopened = host.documents().open(&path).unwrap();
    assert_eq!(reopened.id, id);
    assert!(reopened.can_undo);
    assert!(!reopened.document.is_dirty());
}

#[test]
fn recovered_selection_survives_persistence_and_runtime_id_reallocation() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("original.txt");
    std::fs::write(&path, "saved").unwrap();
    let store: std::sync::Arc<dyn sf_app_core::client_state::WorkspaceStateRepository> =
        std::sync::Arc::new(
            sf_app_desktop::persistence::LocalWorkspaceStateRepository::new(
                root.path().join("session.txt"),
            ),
        );
    let previous_id = {
        let host = BackendHost::start().unwrap();
        let mut editor = sf_editor::state::EditorSession::new_empty(
            host.workspaces(),
            std::sync::Arc::new(NoDialog),
            store.clone(),
            host.documents(),
        );
        editor.open_path(path).unwrap();
        editor.recover_draft("selected recovery 😀").unwrap();
        editor.active_document_id().unwrap().clone()
    };
    let host = BackendHost::start().unwrap();
    let mut editor = sf_editor::state::EditorSession::new_empty(
        host.workspaces(),
        std::sync::Arc::new(NoDialog),
        store.clone(),
        host.documents(),
    );
    editor
        .restore_snapshot(store.load().unwrap().unwrap())
        .unwrap();
    assert_ne!(editor.active_document_id(), Some(&previous_id));
    assert_eq!(editor.tabs().len(), 2);
    assert!(editor.active_path().is_none());
    assert_eq!(editor.active_text().unwrap(), "selected recovery 😀");
    assert_eq!(
        editor.snapshot().active_document_id.as_ref(),
        editor.active_document_id()
    );
}
