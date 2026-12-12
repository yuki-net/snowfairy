use super::*;

/// 権限の無い Session は選択・作成・実行を使えない。一覧は読み取り専用で通る。
#[test]
fn target_operations_require_their_capabilities() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let requested =
        CapabilitySet::try_new([CapabilityId::try_new(capability::WORKSPACE_SYNC).unwrap()])
            .unwrap();
    let (_credential, grant) = grant(&env, Scope::Workspace, "reader", &requested);

    // 一覧は読み取り専用なので通る。
    let response = listed(handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::WorkspaceTargets(WorkspaceTargetsListRequest {
            workspace_id: env.workspace.clone(),
        }),
    ));
    assert_eq!(response.targets.len(), 2);

    // 選択・作成・実行は権限が足りず拒否される。
    for (number, body) in [
        (
            2,
            RequestBody::WorkspaceTargetsSelect(WorkspaceTargetsSelectRequest {
                workspace_id: env.workspace.clone(),
                target_id: "sandbox-1".to_owned(),
            }),
        ),
        (
            3,
            RequestBody::WorkspaceTargetsCreate(WorkspaceTargetsCreateRequest {
                workspace_id: env.workspace.clone(),
                kind: "sandbox".to_owned(),
                label: None,
            }),
        ),
        (
            4,
            RequestBody::WorkspaceTargetsExecStart(WorkspaceTargetsExecStartRequest {
                workspace_id: env.workspace.clone(),
                program: "cargo".to_owned(),
                args: Vec::new(),
                cwd: None,
            }),
        ),
    ] {
        assert!(
            forbidden(handle(&rt, &env, &grant, number, body)),
            "request {number} must be forbidden"
        );
    }
}

/// 実行の開始・出力・終了が、Host の採番した ID で追える。
#[test]
fn exec_start_poll_and_cancel_flow_through_the_remote_handler() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let (_credential, grant) = grant(
        &env,
        Scope::Owner,
        "owner",
        &sf_host::supported_capabilities(),
    );
    let select = handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::WorkspaceTargetsSelect(WorkspaceTargetsSelectRequest {
            workspace_id: env.workspace.clone(),
            target_id: "sandbox-1".to_owned(),
        }),
    );
    assert_eq!(listed(select).selected(), Some("sandbox-1"));

    let ResponseBody::WorkspaceTargetsExecStart(started) = handle(
        &rt,
        &env,
        &grant,
        2,
        RequestBody::WorkspaceTargetsExecStart(WorkspaceTargetsExecStartRequest {
            workspace_id: env.workspace.clone(),
            program: "cargo".to_owned(),
            args: vec!["test".to_owned()],
            cwd: None,
        }),
    ) else {
        panic!("exec.start failed");
    };
    assert!(started.exec_id.starts_with('x'), "Host が採番する");

    let ResponseBody::WorkspaceTargetsExecPoll(polled) = handle(
        &rt,
        &env,
        &grant,
        3,
        RequestBody::WorkspaceTargetsExecPoll(WorkspaceTargetsExecPollRequest {
            workspace_id: env.workspace.clone(),
            exec_id: started.exec_id.clone(),
            offset: 0,
            max_bytes: 1024,
        }),
    ) else {
        panic!("exec.poll failed");
    };
    assert_eq!(polled.exec_id, started.exec_id);
    assert_eq!(polled.exited, Some(0));

    let ResponseBody::WorkspaceTargetsExecCancel(_) = handle(
        &rt,
        &env,
        &grant,
        4,
        RequestBody::WorkspaceTargetsExecCancel(WorkspaceTargetsExecCancelRequest {
            workspace_id: env.workspace.clone(),
            exec_id: started.exec_id,
        }),
    ) else {
        panic!("exec.cancel failed");
    };
}
