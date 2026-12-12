use super::*;
use sf_protocol::wire::capability;

#[test]
fn workspace_registration_is_separate_from_other_host_management() {
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let make_grant = |capabilities: &[&str]| {
        SessionGrant::from_authenticated(
            SessionId::try_new("session-1").unwrap(),
            workspace.clone(),
            CapabilitySet::try_new(
                capabilities
                    .iter()
                    .map(|value| CapabilityId::try_new(*value).unwrap()),
            )
            .unwrap(),
        )
    };
    let register = RequestBody::HostRegister(sf_protocol::wire::HostRegisterRequest {
        root: "absolute".into(),
    });
    let worktree = RequestBody::HostWorktree(sf_protocol::editor_core::TaskId::new("task-1"));
    let user = make_grant(&[capability::WORKSPACES_REGISTER]);
    assert!(user.require_request(&register).is_ok());
    assert!(user.require_request(&worktree).is_err());
    let owner = make_grant(&[capability::HOST_MANAGE]);
    assert!(owner.require_request(&register).is_ok());
    assert!(owner.require_request(&worktree).is_ok());
    assert!(make_grant(&[]).require_request(&register).is_err());
}

#[test]
fn workbench_write_also_requires_read_access() {
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let grant = SessionGrant::from_authenticated(
        SessionId::try_new("session-1").unwrap(),
        workspace.clone(),
        CapabilitySet::try_new([CapabilityId::try_new(capability::WORKBENCH_WRITE).unwrap()])
            .unwrap(),
    );
    let request = RequestBody::WorkbenchPut(sf_protocol::wire::WorkbenchPutRequest {
        workspace_id: workspace,
        expected_revision: 0,
        view: serde_json::json!({}),
    });
    assert_eq!(
        grant.require_request(&request),
        Err(AuthorizationError::CapabilityDenied(
            capability::WORKSPACE_SYNC.into()
        ))
    );
}

#[test]
fn rejects_other_workspace_and_missing_capability() {
    let files = CapabilityId::try_new(capability::FILES_READ).unwrap();
    let extension = CapabilityId::try_new(capability::EXTENSIONS_EXECUTE).unwrap();
    let grant = SessionGrant::from_authenticated(
        SessionId::try_new("session-1").unwrap(),
        WorkspaceId::try_new("workspace-1").unwrap(),
        CapabilitySet::try_new([files.clone()]).unwrap(),
    );

    assert_eq!(
        grant.require_workspace(&WorkspaceId::try_new("workspace-1").unwrap()),
        Ok(())
    );
    assert_eq!(
        grant.require_workspace(&WorkspaceId::try_new("workspace-2").unwrap()),
        Err(AuthorizationError::WorkspaceDenied)
    );
    assert_eq!(grant.require_capability(&files), Ok(()));
    assert!(matches!(
        grant.require_capability(&extension),
        Err(AuthorizationError::CapabilityDenied(_))
    ));

    let file_tree = RequestBody::FileTree(sf_protocol::wire::FileTreeRequest {
        workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
        path: None,
    });
    let extension_dispatch =
        RequestBody::HostExtensionDispatch(sf_protocol::wire::HostExtensionDispatchRequest {
            id: "test.extension".into(),
            operation: "test.v1.run".into(),
            payload: "{}".into(),
        });
    let extension_event =
        RequestBody::HostExtensionEvent(sf_protocol::wire::HostExtensionEventRequest {
            workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
            extension_id: "test.extension".into(),
            topic: "status.changed".into(),
            payload: sf_protocol::wire::ExtensionEventPayload::try_new(serde_json::json!({}))
                .unwrap(),
        });
    assert_eq!(grant.require_request(&file_tree), Ok(()));
    let search = RequestBody::WorkspaceSearch(sf_protocol::wire::WorkspaceSearchRequest {
        workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
        query: "needle".to_owned(),
    });
    assert_eq!(grant.require_request(&search), Ok(()));
    let no_files = SessionGrant::from_authenticated(
        SessionId::try_new("no-files").unwrap(),
        WorkspaceId::try_new("workspace-1").unwrap(),
        CapabilitySet::default(),
    );
    assert_eq!(
        no_files.require_request(&search),
        Err(AuthorizationError::CapabilityDenied(
            capability::FILES_READ.into()
        ))
    );
    let create_directory =
        RequestBody::CreateDirectory(sf_protocol::wire::CreateDirectoryRequest {
            workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
            path: sf_protocol::wire::WorkspaceRelativePath::parse("new-folder").unwrap(),
        });
    assert!(matches!(
        grant.require_request(&create_directory),
        Err(AuthorizationError::CapabilityDenied(_))
    ));
    let write_grant = SessionGrant::from_authenticated(
        SessionId::try_new("writer").unwrap(),
        WorkspaceId::try_new("workspace-1").unwrap(),
        CapabilitySet::try_new([
            CapabilityId::try_new(sf_protocol::wire::capability::FILES_WRITE).unwrap(),
        ])
        .unwrap(),
    );
    assert_eq!(write_grant.require_request(&create_directory), Ok(()));
    assert!(matches!(
        grant.require_request(&extension_dispatch),
        Err(AuthorizationError::CapabilityDenied(_))
    ));
    // 拡張イベントの発行は host.manage を要求する。extensions.execute だけでは
    // extension_id を自由に選べてしまうため、拡張の名前を借りた偽のイベントを
    // 購読 Session へ流せてしまう (#491)。
    assert_eq!(
        grant.require_request(&extension_event),
        Err(AuthorizationError::CapabilityDenied(
            capability::HOST_MANAGE.into()
        ))
    );
    let executor = SessionGrant::from_authenticated(
        SessionId::try_new("executor").unwrap(),
        WorkspaceId::try_new("workspace-1").unwrap(),
        CapabilitySet::try_new([CapabilityId::try_new(capability::EXTENSIONS_EXECUTE).unwrap()])
            .unwrap(),
    );
    assert_eq!(
        executor.require_request(&extension_event),
        Err(AuthorizationError::CapabilityDenied(
            capability::HOST_MANAGE.into()
        ))
    );
    // host.manage を持つ Session だけが wire から発行できる。
    let owner = SessionGrant::from_authenticated(
        SessionId::try_new("owner").unwrap(),
        WorkspaceId::try_new("workspace-1").unwrap(),
        CapabilitySet::try_new([CapabilityId::try_new(capability::HOST_MANAGE).unwrap()]).unwrap(),
    );
    assert_eq!(owner.require_request(&extension_event), Ok(()));
}

/// host.* 管理操作と DocumentRelocate は host.manage を要求する。
/// Workspace 限定の pairing では host.* が除かれるため、常に拒否される。
/// 招待は Workspace を切り替えられる Session だけが要求でき、接続先の列挙は
/// 接続済みなら誰でも要求できる。
#[test]
fn host_management_requests_require_host_manage() {
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let make_grant = |capabilities: &[&str]| {
        SessionGrant::from_authenticated(
            SessionId::try_new("session-1").unwrap(),
            workspace.clone(),
            CapabilitySet::try_new(
                capabilities
                    .iter()
                    .map(|value| CapabilityId::try_new(*value).unwrap()),
            )
            .unwrap(),
        )
    };
    let reader = make_grant(&[capability::WORKSPACES, capability::FILES_READ]);
    // 接続先の候補は、接続済みなら誰でも要求できる。
    assert_eq!(
        reader.require_request(&RequestBody::HostAddressList(
            sf_protocol::wire::HostAddressListRequest {}
        )),
        Ok(())
    );
    // 招待は Workspace を切り替えられる Session に限る。切り替えられないゲストが
    // 発行できると、切り替え可能な credential を配れてしまう。
    assert!(
        reader
            .require_request(&RequestBody::HostInvite(
                sf_protocol::wire::HostInviteRequest::default()
            ))
            .is_err(),
        "workspace-limited session must not mint an invitation"
    );
    let switcher = make_grant(&[capability::WORKSPACES, capability::WORKSPACES_SWITCH]);
    assert_eq!(
        switcher.require_request(&RequestBody::HostInvite(
            sf_protocol::wire::HostInviteRequest::default()
        )),
        Ok(())
    );
    let requests = [
        RequestBody::HostDeviceList(sf_protocol::wire::HostDeviceListRequest {}),
        RequestBody::HostDeviceRevoke(sf_protocol::wire::HostDeviceRevokeRequest {
            device_id: "device-1".into(),
        }),
        RequestBody::HostWorktree(sf_protocol::editor_core::TaskId::new("task-1")),
        RequestBody::DocumentRelocate(sf_protocol::wire::DocumentRelocateRequest {
            document_id: sf_protocol::wire::DocumentId::try_new("doc-1").unwrap(),
            destination_workspace: workspace.clone(),
            base_revision: sf_protocol::wire::Revision::new(1),
            path: sf_protocol::wire::WorkspaceRelativePath::parse("new.ts").unwrap(),
        }),
    ];
    for request in &requests {
        assert_eq!(
            reader.require_request(request),
            Err(AuthorizationError::CapabilityDenied(
                capability::HOST_MANAGE.into()
            )),
            "{} must require host.manage",
            request.method()
        );
    }
    let owner = make_grant(&[capability::HOST_MANAGE]);
    for request in &requests {
        assert_eq!(owner.require_request(request), Ok(()));
    }
}
