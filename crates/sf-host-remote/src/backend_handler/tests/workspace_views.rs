use super::*;

#[test]
fn view_state_content_reaches_only_sessions_with_workspace_sync() {
    let root = tempfile::tempdir().unwrap();
    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let state = BackendState::new([WorkspaceRegistration::new(
        workspace_id.clone(),
        "Workspace",
        root.path().to_owned(),
        Arc::new(EmptyFiles),
    )])
    .unwrap();
    let handler = BackendRemoteHandler::new(BackendService::start(state).unwrap());
    let viewer = session_grant(
        "viewer",
        &workspace_id,
        &[
            sf_protocol::wire::capability::WORKSPACES_CONNECT,
            sf_protocol::wire::capability::WORKSPACE_SYNC,
            sf_protocol::wire::capability::WORKBENCH_WRITE,
        ],
    );
    // 共有を購読できない Session も接続でき、event の連番は同じものを受け取る。
    let blind = session_grant(
        "blind",
        &workspace_id,
        &[sf_protocol::wire::capability::WORKSPACES_CONNECT],
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    for (number, grant) in [(1_u64, viewer.clone()), (2, blind.clone())] {
        let connected = runtime.block_on(handler.handle(
            grant,
            request(
                number,
                RequestBody::WorkspaceConnect(WorkspaceConnectRequest {
                    workspace_id: workspace_id.clone(),
                }),
            ),
        ));
        assert!(matches!(connected.body, ResponseBody::WorkspaceConnect(_)));
    }
    let mut viewer_events = runtime
        .block_on(handler.subscribe(viewer.clone()))
        .unwrap()
        .expect("Session へ event を配る");
    let mut blind_events = runtime
        .block_on(handler.subscribe(blind.clone()))
        .unwrap()
        .expect("Session へ event を配る");

    let subscribed = runtime.block_on(handler.handle(
        viewer.clone(),
        request(
            3,
            RequestBody::WorkspaceViewSubscribe(WorkspaceViewSubscribeRequest {
                workspace_id: workspace_id.clone(),
            }),
        ),
    ));
    assert!(matches!(
        subscribed.body,
        ResponseBody::WorkspaceViewSubscribe(_)
    ));

    let mut blind_sequence = None;
    for (number, revision) in [(4_u64, 1_u64), (5, 2)] {
        let updated = runtime.block_on(handler.handle(
            viewer.clone(),
            request(
                number,
                RequestBody::WorkspaceViewUpdate(WorkspaceViewUpdateRequest {
                    workspace_id: workspace_id.clone(),
                    view: shared_view(),
                }),
            ),
        ));
        assert!(matches!(updated.body, ResponseBody::WorkspaceViewUpdate(_)));

        let viewer_event = next_view_event(&runtime, &mut viewer_events);
        let blind_event = next_view_event(&runtime, &mut blind_events);
        assert_eq!(blind_event.event_sequence, viewer_event.event_sequence);
        if let Some(previous) = blind_sequence {
            assert_eq!(blind_event.event_sequence.value(), previous + 1);
        }
        blind_sequence = Some(blind_event.event_sequence.value());

        let EventBody::WorkspaceViewChanged {
            revision: seen,
            view,
            ..
        } = viewer_event.body
        else {
            unreachable!("next_view_event は view event に限定している")
        };
        assert_eq!(seen, revision);
        assert_eq!(
            view.expect("workspace.sync を持つ Session は内容を受け取る")
                .active_path,
            Some(WorkspaceRelativePath::parse("src/secret.rs").unwrap())
        );

        let EventBody::WorkspaceViewChanged {
            revision: seen,
            view,
            ..
        } = blind_event.body
        else {
            unreachable!("next_view_event は view event に限定している")
        };
        assert_eq!(seen, revision);
        assert!(
            view.is_none(),
            "workspace.sync を持たない Session に view の内容を配らない"
        );
    }
    handler.disconnect(&viewer);
    handler.disconnect(&blind);
}
