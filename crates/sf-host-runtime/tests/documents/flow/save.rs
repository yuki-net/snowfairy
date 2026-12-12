use super::*;

#[test]
fn dirty_document_survives_close_disconnect_and_external_save_conflict() {
    let root = tempfile::tempdir().unwrap();
    let (service, session, workspace_id) = service(root.path(), "workspace-1", "session-1");
    connect(&service, &session, workspace_id.clone(), 1);

    let ResponseBody::DocumentCreate(created) = dispatch(
        &service,
        &session,
        2,
        RequestBody::DocumentCreate(DocumentCreateRequest {
            workspace_id: workspace_id.clone(),
            path: WorkspaceRelativePath::parse("new.ts").unwrap(),
            encoding: DocumentEncoding::Utf8,
            content: "x".to_owned(),
        }),
    ) else {
        panic!("expected created document");
    };
    assert!(created.document.dirty);
    let document_id = created.document.document_id;
    assert!(matches!(
        dispatch(
            &service,
            &session,
            3,
            RequestBody::DocumentSave(DocumentSaveRequest {
                document_id: document_id.clone(),
                base_revision: Revision::new(1),
            }),
        ),
        ResponseBody::DocumentSave(_)
    ));

    let transaction =
        DocumentTransaction::try_new(vec![DocumentTextEdit::try_new(0, 1, "y").unwrap()]).unwrap();
    assert!(matches!(
        dispatch(
            &service,
            &session,
            4,
            RequestBody::DocumentEdit(DocumentEditRequest {
                document_id: document_id.clone(),
                base_revision: Revision::new(1),
                transaction,
            }),
        ),
        ResponseBody::DocumentEdit(_)
    ));
    fs::write(root.path().join("new.ts"), "external").unwrap();
    assert!(matches!(
        dispatch(
            &service,
            &session,
            5,
            RequestBody::DocumentSave(DocumentSaveRequest {
                document_id: document_id.clone(),
                base_revision: Revision::new(2),
            }),
        ),
        ResponseBody::Error(_)
    ));

    let ResponseBody::DocumentUndo(undone) = dispatch(
        &service,
        &session,
        6,
        RequestBody::DocumentUndo(DocumentHistoryRequest {
            document_id: document_id.clone(),
            base_revision: Revision::new(2),
        }),
    ) else {
        panic!("expected undo response");
    };
    assert_eq!(undone.document.content, "x");
    assert_eq!(undone.document.revision, Revision::new(3));
    let ResponseBody::DocumentRedo(redone) = dispatch(
        &service,
        &session,
        7,
        RequestBody::DocumentRedo(DocumentHistoryRequest {
            document_id: document_id.clone(),
            base_revision: Revision::new(3),
        }),
    ) else {
        panic!("expected redo response");
    };
    assert_eq!(redone.document.content, "y");
    assert!(redone.document.dirty);

    assert!(matches!(
        dispatch(
            &service,
            &session,
            8,
            RequestBody::DocumentClose(DocumentCloseRequest { document_id }),
        ),
        ResponseBody::DocumentClose(_)
    ));
    service.disconnect(session.session_id).unwrap();

    let reconnected = BackendSession::new(
        SessionId::try_new("session-2").unwrap(),
        workspace_id.clone(),
    );
    connect(&service, &reconnected, workspace_id.clone(), 9);
    let ResponseBody::SnapshotResync(snapshot) = dispatch(
        &service,
        &reconnected,
        10,
        RequestBody::SnapshotResync(SnapshotRequest {
            workspace_id,
            reason: SnapshotReason::Reconnect,
        }),
    ) else {
        panic!("expected reconnect snapshot");
    };
    assert_eq!(snapshot.snapshot.documents[0].content, "y");
    assert!(snapshot.snapshot.documents[0].dirty);
}

#[test]
fn history_without_a_change_does_not_advance_revision_or_publish_an_event() {
    let root = tempfile::tempdir().unwrap();
    let (service, session, workspace_id) = service(root.path(), "workspace-1", "session-1");
    connect(&service, &session, workspace_id.clone(), 1);
    let events = service.subscribe(session.clone()).unwrap();

    let ResponseBody::DocumentCreate(created) = dispatch(
        &service,
        &session,
        2,
        RequestBody::DocumentCreate(DocumentCreateRequest {
            workspace_id,
            path: WorkspaceRelativePath::parse("new.ts").unwrap(),
            encoding: DocumentEncoding::Utf8,
            content: String::new(),
        }),
    ) else {
        panic!("expected created document");
    };
    events.recv_timeout(Duration::from_secs(1)).unwrap();

    let ResponseBody::DocumentUndo(undone) = dispatch(
        &service,
        &session,
        3,
        RequestBody::DocumentUndo(DocumentHistoryRequest {
            document_id: created.document.document_id,
            base_revision: Revision::new(1),
        }),
    ) else {
        panic!("expected undo response");
    };
    assert_eq!(undone.document.revision, Revision::new(1));
    assert!(events.recv_timeout(Duration::from_millis(20)).is_err());
}
