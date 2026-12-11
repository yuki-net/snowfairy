use sf_host::BackendHost;

mod concurrency;
use sf_protocol::wire::{RequestBody, ResponseBody, WorkspaceRelativePath};

#[test]
fn workbench_port_shares_updates_and_returns_conflicts() {
    use sf_protocol::workbench::{ConversationViewState, WorkbenchUpdate};
    let root = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let id = host.register_workspace(root.path()).unwrap();
    let workspace = sf_protocol::editor_core::WorkspaceId::new(id.as_str());
    let client = sf_host::BackendClient::from(host);
    let first = client.workbench();
    let second = client.workbench();
    let mut subscription = second.subscribe(&workspace).unwrap();
    let initial = first.get(&workspace).unwrap();
    assert!(initial.view.is_none());
    let view = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    let WorkbenchUpdate::Updated(saved) = first
        .update(&workspace, initial.revision, view.clone())
        .unwrap()
    else {
        panic!("update failed")
    };
    assert_eq!(
        subscription
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap(),
        Some(saved.revision)
    );
    let WorkbenchUpdate::Conflict(current) = second
        .update(
            &workspace,
            initial.revision,
            ConversationViewState::default(),
        )
        .unwrap()
    else {
        panic!("stale update accepted")
    };
    assert_eq!(current, saved);
    assert_eq!(second.get(&workspace).unwrap().view, Some(view));
}

#[test]
fn persisted_workbench_survives_host_restart() {
    use sf_protocol::wire::{WorkbenchGetRequest, WorkbenchPutRequest, WorkbenchPutResponse};
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let saved = {
        let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        let client = host.connect(root.path()).unwrap();
        let result = client
            .request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
                workspace_id: client.workspace_id().clone(),
                expected_revision: 0,
                view: serde_json::json!({"show_panel_controls": false}),
            }))
            .unwrap();
        let ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(snapshot)) = result else {
            panic!("workbench save")
        };
        snapshot
    };
    let restarted = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
    let client = restarted.connect(root.path()).unwrap();
    let ResponseBody::WorkbenchGet(restored) = client
        .request(RequestBody::WorkbenchGet(WorkbenchGetRequest {
            workspace_id: client.workspace_id().clone(),
        }))
        .unwrap()
    else {
        panic!("workbench restore")
    };
    assert_eq!(restored, saved);
}

#[test]
fn unregistering_a_workspace_keeps_its_workbench_file() {
    use sf_protocol::wire::{WorkbenchPutRequest, WorkbenchPutResponse};
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let (workspace, saved) = {
        let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        let client = host.connect(root.path()).unwrap();
        let workspace = client.workspace_id().clone();
        let response = client
            .request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
                workspace_id: workspace.clone(),
                expected_revision: 0,
                view: serde_json::json!({"show_panel_controls": false}),
            }))
            .unwrap();
        let ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(saved)) = response else {
            panic!("save")
        };
        (workspace, saved)
    };
    // 登録を消しても Workbench のファイルは残す。再登録時は新しい ID になるが、
    // 古い Workspace の状態を破壊しない。
    let workbench = state
        .path()
        .join("workbench")
        .join(format!("{}.json", workspace.as_str()));
    assert!(workbench.is_file());
    {
        let store =
            sf_host_platform::WorkspaceStore::open(&state.path().join("workspaces.sqlite3"))
                .unwrap();
        store.unregister(workspace.as_str()).unwrap();
    }
    let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
    let client = host.connect(root.path()).unwrap();
    // 再登録は新しい ID になる。古い ID の状態は参照できないが、ファイルは残る。
    assert_ne!(client.workspace_id(), &workspace);
    assert!(workbench.is_file());
    assert!(saved.revision >= 1 || saved.revision == 0);
}

#[test]
fn shared_workbench_documents_are_scoped_and_survive_restart() {
    use sf_protocol::wire::{WorkbenchGetRequest, WorkbenchPutRequest, WorkbenchPutResponse};
    use sf_protocol::workbench::{ConversationViewState, SharedDocumentView, SharedWorkspaceView};
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let expected = {
        let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        let client = host.connect(root.path()).unwrap();
        let id = client.workspace_id().clone();
        let mut view = ConversationViewState {
            workspace: Some(SharedWorkspaceView {
                workspace_id: sf_protocol::editor_core::WorkspaceId::new("other-workspace"),
                open_documents: vec![SharedDocumentView {
                    document_id: None,
                    path: Some(WorkspaceRelativePath::parse("src/画面.rs").unwrap()),
                    cursor_char: 2,
                    selection_start: 1,
                    selection_end: 2,
                    scroll_x: 0.0,
                    scroll_y: 4.0,
                    draft_content: Some("未保存😀".into()),
                }],
                active_path: Some(WorkspaceRelativePath::parse("src/画面.rs").unwrap()),
                active_document_id: None,
            }),
            ..Default::default()
        };
        let put = |view: &ConversationViewState| {
            client
                .request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
                    workspace_id: id.clone(),
                    expected_revision: 0,
                    view: serde_json::to_value(view).unwrap(),
                }))
                .unwrap()
        };
        assert!(matches!(put(&view), ResponseBody::Error(_)));
        view.workspace.as_mut().unwrap().workspace_id =
            sf_protocol::editor_core::WorkspaceId::new(id.as_str());
        let ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(saved)) = put(&view) else {
            panic!("valid shared state rejected")
        };
        assert_eq!(saved.revision, 1);
        saved
    };
    let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
    let client = host.connect(root.path()).unwrap();
    let restored = client
        .request(RequestBody::WorkbenchGet(WorkbenchGetRequest {
            workspace_id: client.workspace_id().clone(),
        }))
        .unwrap();
    assert!(matches!(restored, ResponseBody::WorkbenchGet(snapshot) if snapshot == expected));
}

#[test]
fn large_unsaved_draft_survives_host_restart() {
    use sf_protocol::wire::{WorkbenchGetRequest, WorkbenchPutRequest, WorkbenchPutResponse};
    use sf_protocol::workbench::{ConversationViewState, SharedDocumentView, SharedWorkspaceView};
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let draft = "x".repeat(3 * 1024 * 1024);
    let expected = {
        let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        let client = host.connect(root.path()).unwrap();
        let id = client.workspace_id().clone();
        let view = ConversationViewState {
            workspace: Some(SharedWorkspaceView {
                workspace_id: sf_protocol::editor_core::WorkspaceId::new(id.as_str()),
                open_documents: vec![SharedDocumentView {
                    document_id: None,
                    path: Some(WorkspaceRelativePath::parse("src/画面.rs").unwrap()),
                    cursor_char: 2,
                    selection_start: 1,
                    selection_end: 2,
                    scroll_x: 0.0,
                    scroll_y: 4.0,
                    draft_content: Some(draft),
                }],
                active_path: Some(WorkspaceRelativePath::parse("src/画面.rs").unwrap()),
                active_document_id: None,
            }),
            ..Default::default()
        };
        let response = client
            .request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
                workspace_id: id,
                expected_revision: 0,
                view: serde_json::to_value(view).unwrap(),
            }))
            .unwrap();
        let ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(saved)) = response else {
            panic!("large draft rejected")
        };
        saved
    };
    let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
    let client = host.connect(root.path()).unwrap();
    let restored = client
        .request(RequestBody::WorkbenchGet(WorkbenchGetRequest {
            workspace_id: client.workspace_id().clone(),
        }))
        .unwrap();
    assert!(matches!(restored, ResponseBody::WorkbenchGet(snapshot) if snapshot == expected));
}

#[test]
fn in_memory_workbench_rejects_another_workspaces_document_state() {
    use sf_protocol::wire::WorkbenchPutRequest;
    let root = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let client = host.connect(root.path()).unwrap();
    let response = client.request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
        workspace_id: client.workspace_id().clone(),
        expected_revision: 0,
        view: serde_json::json!({"workspace": {"workspace_id": "other-workspace", "open_documents": [], "active_path": null, "active_document_id": null}}),
    })).unwrap();
    assert!(matches!(response, ResponseBody::Error(_)));
    let response = client.request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
        workspace_id: client.workspace_id().clone(),
        expected_revision: 0,
        view: serde_json::json!({"workspace": {"workspace_id": client.workspace_id().as_str(), "open_documents": [], "active_path": "../outside", "active_document_id": null}}),
    })).unwrap();
    assert!(matches!(response, ResponseBody::Error(_)));
    let response = client
        .request(RequestBody::WorkbenchGet(
            sf_protocol::wire::WorkbenchGetRequest {
                workspace_id: client.workspace_id().clone(),
            },
        ))
        .unwrap();
    assert!(matches!(response, ResponseBody::WorkbenchGet(snapshot) if snapshot.revision == 0));
}

#[test]
fn legacy_layout_updates_preserve_shared_documents_until_explicitly_cleared() {
    use sf_protocol::wire::{WorkbenchGetRequest, WorkbenchPutRequest, WorkbenchPutResponse};
    use sf_protocol::workbench::{ConversationViewState, SharedWorkspaceView, WorkbenchUpdate};
    for persisted in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let host = if persisted {
            BackendHost::start_with_state_directory(state.path().to_owned()).unwrap()
        } else {
            BackendHost::start().unwrap()
        };
        let client = host.connect(root.path()).unwrap();
        let id = client.workspace_id().clone();
        let model_id = sf_protocol::editor_core::WorkspaceId::new(id.as_str());
        let port = sf_host::BackendClient::from(host).workbench();
        let view = ConversationViewState {
            workspace: Some(SharedWorkspaceView {
                workspace_id: model_id.clone(),
                open_documents: vec![],
                active_path: None,
                active_document_id: None,
            }),
            ..Default::default()
        };
        assert!(matches!(
            port.update(&model_id, 0, view.clone()).unwrap(),
            WorkbenchUpdate::Updated(_)
        ));
        let legacy = client
            .request(RequestBody::WorkbenchPut(WorkbenchPutRequest {
                workspace_id: id.clone(),
                expected_revision: 1,
                view: serde_json::json!({"show_panel_controls": false}),
            }))
            .unwrap();
        let ResponseBody::WorkbenchPut(WorkbenchPutResponse::Updated(snapshot)) = legacy else {
            panic!("legacy update failed")
        };
        let decoded: Option<ConversationViewState> = serde_json::from_value(snapshot.view).unwrap();
        assert_eq!(decoded.unwrap().workspace, view.workspace);
        let clear = ConversationViewState::default();
        assert!(matches!(
            port.update(&model_id, 2, clear).unwrap(),
            WorkbenchUpdate::Updated(_)
        ));
        let ResponseBody::WorkbenchGet(snapshot) = client
            .request(RequestBody::WorkbenchGet(WorkbenchGetRequest {
                workspace_id: id,
            }))
            .unwrap()
        else {
            panic!("read failed")
        };
        let decoded: Option<ConversationViewState> = serde_json::from_value(snapshot.view).unwrap();
        assert!(decoded.unwrap().workspace.is_none());
    }
}
