use super::*;
use crate::wire::WorkspaceId;

#[test]
fn workbench_write_requires_its_own_capability_and_workspace() {
    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let read = RequestBody::WorkbenchGet(crate::wire::WorkbenchGetRequest {
        workspace_id: workspace_id.clone(),
    });
    let write = RequestBody::WorkbenchPut(crate::wire::WorkbenchPutRequest {
        workspace_id: workspace_id.clone(),
        expected_revision: 0,
        view: serde_json::json!({}),
    });
    assert_eq!(read.required_capability(), Some(capability::WORKSPACE_SYNC));
    assert_eq!(
        write.required_capability(),
        Some(capability::WORKBENCH_WRITE)
    );
    assert_eq!(write.workspace_id(), Some(&workspace_id));
}

#[test]
fn document_discard_is_revision_checked_write_operation() {
    let request = RequestBody::DocumentDiscard(crate::wire::DocumentDiscardRequest {
        document_id: crate::wire::DocumentId::try_new("document-1").unwrap(),
        base_revision: crate::wire::Revision::new(12),
    });
    assert_eq!(request.method(), "document.discard");
    assert_eq!(
        request.required_capability(),
        Some(capability::DOCUMENTS_WRITE)
    );
    assert_eq!(request.workspace_id(), None);
    let encoded = serde_json::to_string(&request).unwrap();
    assert_eq!(
        serde_json::from_str::<RequestBody>(&encoded).unwrap(),
        request
    );
    assert!(encoded.contains("\"base_revision\":12"));
}

#[test]
fn legacy_terminal_request_is_rejected() {
    let value = serde_json::json!({"type": "terminal.start", "payload": {}});
    assert!(serde_json::from_value::<RequestBody>(value).is_err());
}

#[test]
fn terminal_requests_are_scoped_to_their_workspace_and_capability() {
    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let request = RequestBody::Terminal(crate::wire::TerminalRequest::List {
        workspace_id: workspace_id.clone(),
        cwd: Some(crate::wire::WorkspaceRelativePath::parse("crates/app").unwrap()),
    });
    assert_eq!(request.method(), "terminal");
    assert_eq!(
        request.required_capability(),
        Some(capability::WORKSPACE_TERMINAL)
    );
    assert_eq!(request.workspace_id(), Some(&workspace_id));
    let encoded = serde_json::to_string(&request).unwrap();
    assert_eq!(
        serde_json::from_str::<RequestBody>(&encoded).unwrap(),
        request
    );
}

#[test]
fn view_state_sharing_separates_subscription_from_updates() {
    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let subscribe =
        RequestBody::WorkspaceViewSubscribe(crate::wire::WorkspaceViewSubscribeRequest {
            workspace_id: workspace_id.clone(),
        });
    let unsubscribe =
        RequestBody::WorkspaceViewUnsubscribe(crate::wire::WorkspaceViewUnsubscribeRequest {
            workspace_id: workspace_id.clone(),
        });
    let update = RequestBody::WorkspaceViewUpdate(crate::wire::WorkspaceViewUpdateRequest {
        workspace_id: workspace_id.clone(),
        view: crate::wire::WorkspaceView {
            open_documents: Vec::new(),
            active_path: None,
            active_document_id: None,
        },
    });

    assert_eq!(subscribe.method(), "workspace.view.subscribe");
    assert_eq!(unsubscribe.method(), "workspace.view.unsubscribe");
    assert_eq!(update.method(), "workspace.view.update");
    assert_eq!(
        subscribe.required_capability(),
        Some(capability::WORKSPACE_SYNC)
    );
    assert_eq!(
        unsubscribe.required_capability(),
        Some(capability::WORKSPACE_SYNC)
    );
    assert_eq!(
        update.required_capability(),
        Some(capability::WORKBENCH_WRITE)
    );
    assert_eq!(update.workspace_id(), Some(&workspace_id));
}

#[test]
fn workspace_search_requires_file_read_and_names_its_workspace() {
    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let request = RequestBody::WorkspaceSearch(crate::wire::WorkspaceSearchRequest {
        workspace_id: workspace_id.clone(),
        query: "needle".to_owned(),
    });

    assert_eq!(request.method(), "workspace.search");
    assert_eq!(request.required_capability(), Some(capability::FILES_READ));
    assert_eq!(request.workspace_id(), Some(&workspace_id));
    let encoded = serde_json::to_string(&request).unwrap();
    assert!(encoded.contains(r#""type":"workspace.search""#));
    assert_eq!(
        serde_json::from_str::<RequestBody>(&encoded).unwrap(),
        request
    );
}

#[test]
fn direct_workspace_is_exposed_before_resource_dispatch() {
    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let tree = RequestBody::FileTree(crate::wire::FileTreeRequest {
        workspace_id: workspace_id.clone(),
        path: None,
    });
    assert_eq!(tree.workspace_id(), Some(&workspace_id));
}

#[test]
fn invitation_requests_need_only_the_capability_they_use() {
    let invite = RequestBody::HostInvite(crate::wire::HostInviteRequest::default());
    assert_eq!(invite.method(), "host.invite");
    // 招待は Workspace を切り替えられる Session に限る。
    assert_eq!(invite.required_capability(), Some("workspace.switch"));
    assert_eq!(invite.workspace_id(), None);
    let encoded = serde_json::to_string(&invite).unwrap();
    assert_eq!(encoded, r#"{"type":"host.invite","payload":{}}"#);
    assert_eq!(
        serde_json::from_str::<RequestBody>(&encoded).unwrap(),
        invite
    );
    let addresses = RequestBody::HostAddressList(crate::wire::HostAddressListRequest {});
    assert_eq!(addresses.method(), "host.addresses.list");
    // 接続先の候補は、接続済みの Session なら誰でも要求できる。
    assert_eq!(addresses.required_capability(), None);
}
