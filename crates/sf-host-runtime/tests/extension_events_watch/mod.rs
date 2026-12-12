use super::*;

#[test]
fn watch_subscribe_sends_initial_burst_and_forwards_workspace_notifications() {
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let (fixture, mut watchers) =
        service_with_workspaces(&["dev.example.git"], &["workspace-1", "workspace-2"]);
    let service = &fixture.service;
    let (_, files) = watchers.remove(0);
    let (_, other_files) = watchers.remove(0);
    let actor = session("session-actor", &workspace);
    connect(service, &actor);
    let _session_events = service.subscribe(actor.clone()).unwrap();

    let watch = service
        .subscribe_extension_watch("dev.example.git", workspace.clone())
        .unwrap();

    // 購読直後に snapshot 的な初期 burst が届く。
    assert!(matches!(
        next_event(&watch),
        EventBody::WorkspaceChanged { ref workspace_id } if workspace_id == &workspace
    ));
    assert!(matches!(
        next_event(&watch),
        EventBody::FilesChanged { ref workspace_id } if workspace_id == &workspace
    ));

    // 外部ファイル変更は既存の files.changed としてそのまま転送される。
    files.send(()).unwrap();
    assert!(matches!(
        next_event(&watch),
        EventBody::FilesChanged { ref workspace_id } if workspace_id == &workspace
    ));

    // Workspace 操作による workspace.changed も転送される。
    let response = service
        .dispatch(
            actor.clone(),
            envelope(
                "mkdir",
                RequestBody::CreateDirectory(CreateDirectoryRequest {
                    workspace_id: workspace.clone(),
                    path: WorkspaceRelativePath::parse("new-dir").unwrap(),
                }),
            ),
        )
        .unwrap();
    assert!(matches!(response.body, ResponseBody::CreateDirectory(_)));
    assert!(matches!(
        next_event(&watch),
        EventBody::WorkspaceChanged { ref workspace_id } if workspace_id == &workspace
    ));

    // 購読していない別 Workspace の変化は転送されない。
    other_files.send(()).unwrap();
    assert_no_event(&watch);
}

#[test]
fn watch_unsubscribe_stops_forwarding_and_resubscribe_replays_the_burst() {
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let (fixture, mut watchers) = service_with_workspaces(&["dev.example.git"], &["workspace-1"]);
    let service = &fixture.service;
    let (_, files) = watchers.remove(0);

    let watch = service
        .subscribe_extension_watch("dev.example.git", workspace.clone())
        .unwrap();
    assert!(matches!(
        next_event(&watch),
        EventBody::WorkspaceChanged { .. }
    ));
    assert!(matches!(next_event(&watch), EventBody::FilesChanged { .. }));

    service
        .unsubscribe_extension_watch("dev.example.git")
        .unwrap();
    files.send(()).unwrap();
    assert_no_event(&watch);

    // 拡張プロセスの再起動後の再購読では、同じ初期 burst で再同期する。
    let resubscribed = service
        .subscribe_extension_watch("dev.example.git", workspace.clone())
        .unwrap();
    assert!(matches!(
        next_event(&resubscribed),
        EventBody::WorkspaceChanged { ref workspace_id } if workspace_id == &workspace
    ));
    assert!(matches!(
        next_event(&resubscribed),
        EventBody::FilesChanged { ref workspace_id } if workspace_id == &workspace
    ));
    files.send(()).unwrap();
    assert!(matches!(
        next_event(&resubscribed),
        EventBody::FilesChanged { .. }
    ));

    // 解除は冪等。
    service
        .unsubscribe_extension_watch("dev.example.git")
        .unwrap();
    service
        .unsubscribe_extension_watch("dev.example.git")
        .unwrap();
}

#[test]
fn watch_subscribe_rejects_unknown_extension_and_workspace() {
    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let (fixture, _watchers) = service_with_workspaces(&["dev.example.git"], &["workspace-1"]);
    let service = &fixture.service;

    assert!(
        service
            .subscribe_extension_watch("dev.example.unknown", workspace.clone())
            .is_err()
    );
    assert!(
        service
            .subscribe_extension_watch(
                "dev.example.git",
                WorkspaceId::try_new("workspace-missing").unwrap()
            )
            .is_err()
    );
}
