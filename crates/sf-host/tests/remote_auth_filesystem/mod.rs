use super::*;

/// user session は workspace 一覧・登録ができても、host の filesystem は解決できない。
#[test]
fn user_session_lists_and_registers_workspaces_without_host_management() {
    let env = env();
    let rt = runtime();
    let (_credential, grant) = grant(
        &env,
        Scope::User,
        "user-client",
        &sf_host::supported_capabilities(),
    );
    let switch = CapabilityId::try_new(capability::WORKSPACES_SWITCH).unwrap();
    let manage = CapabilityId::try_new(capability::HOST_MANAGE).unwrap();
    assert!(grant.capabilities().contains(&switch));
    assert!(!grant.capabilities().contains(&manage));

    let ResponseBody::WorkspaceList(scoped) = handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::WorkspaceList(WorkspaceListRequest::default()),
    ) else {
        panic!("scoped list")
    };
    assert_eq!(scoped.workspaces.len(), 1);
    assert_eq!(scoped.workspaces[0].workspace_id, env.workspace);

    let extra = tempfile::tempdir().unwrap();
    assert!(matches!(
        handle(
            &rt,
            &env,
            &grant,
            2,
            RequestBody::HostRegister(HostRegisterRequest {
                root: extra.path().to_string_lossy().into_owned()
            })
        ),
        ResponseBody::HostRegister(_)
    ));
    let ResponseBody::WorkspaceList(list) = handle(
        &rt,
        &env,
        &grant,
        3,
        RequestBody::WorkspaceList(WorkspaceListRequest::default()),
    ) else {
        panic!("user list")
    };
    assert_eq!(list.workspaces.len(), 2);
    assert!(
        list.workspaces
            .iter()
            .any(|workspace| workspace.workspace_id != env.workspace)
    );
    assert!(forbidden(handle(
        &rt,
        &env,
        &grant,
        4,
        RequestBody::HostWorktree(sf_protocol::editor_core::TaskId::new("untrusted"))
    )));
}
