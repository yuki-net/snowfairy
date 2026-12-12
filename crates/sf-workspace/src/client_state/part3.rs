fn wait_for(
    watch: &SessionViewWatch,
    workspace: &WorkspaceId,
    last: u64,
) -> (u64, WorkspaceView) {
    for _ in 0..200 {
        if let Some((sequence, _, view)) = watch.take_if_changed(workspace, last) {
            return (sequence, view);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("共有 view が届きません");
}

#[test]
fn empty_workspace_is_synced_so_the_first_tab_can_be_published() {
    // まだ誰も共有していない Workspace（snapshot の view が null）でも、
    // 参加した Client は自分のタブ構成を送れる。
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let watch = SessionViewWatch::new();
    let session =
        SessionViewSession::start(shared.clone(), workspace.clone(), watch.clone()).unwrap();
    assert!(
        watch.is_synced(&workspace),
        "空の snapshot で参加が完了していません"
    );
    session
        .publish(SharedView::view("document-a"))
        .expect("最初のタブ構成を共有できる");
    session.close();
}

#[test]
fn update_is_applied_to_other_subscribers_as_the_latest_value() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let writer_watch = SessionViewWatch::new();
    let reader_watch = SessionViewWatch::new();
    let writer = SessionViewSession::start(shared.clone(), workspace.clone(), writer_watch.clone())
        .unwrap();
    let reader = SessionViewSession::start(shared.clone(), workspace.clone(), reader_watch.clone())
        .unwrap();
    writer
        .publish(SharedView::view("document-a"))
        .expect("update が受理されません");
    let (_, view) = wait_for(&reader_watch, &workspace, 0);
    assert_eq!(
        view.active_document_id,
        Some(sf_protocol::editor_core::DocumentId::new("document-a"))
    );
    // 自分の更新は自分の watch へ戻さない。loop しない。
    assert!(writer_watch.take_if_changed(&workspace, 0).is_none());
    reader.close();
    writer.close();
}

#[test]
fn echo_arriving_before_the_update_response_is_not_applied_to_the_writer() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    // 応答より先に自分の更新の echo を配る Host を模す。受理 revision の確定前に
    // echo を適用すると、自分の watch に自分の更新が戻って再送ループになる。
    shared.echo_before_return();
    let writer_watch = SessionViewWatch::new();
    let writer = SessionViewSession::start(
        shared.clone(),
        workspace.clone(),
        writer_watch.clone(),
    )
    .unwrap();
    writer
        .publish(SharedView::view("document-a"))
        .expect("update が受理されません");
    assert!(writer_watch.take_if_changed(&workspace, 0).is_none());
    writer.close();
}

#[test]
fn close_stops_receiving_later_changes() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let writer_watch = SessionViewWatch::new();
    let reader_watch = SessionViewWatch::new();
    let writer = SessionViewSession::start(shared.clone(), workspace.clone(), writer_watch.clone())
        .unwrap();
    let reader = SessionViewSession::start(shared.clone(), workspace.clone(), reader_watch.clone())
        .unwrap();
    writer.publish(SharedView::view("document-a")).unwrap();
    let (last, _) = wait_for(&reader_watch, &workspace, 0);
    reader.close();
    writer.publish(SharedView::view("document-b")).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(reader_watch.take_if_changed(&workspace, last).is_none());
    writer.close();
}

#[test]
fn resync_replaces_a_stale_local_revision_with_the_host_value() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let watch = SessionViewWatch::new();
    let session =
        SessionViewSession::start(shared.clone(), workspace.clone(), watch.clone()).unwrap();
    shared
        .update(&workspace, SharedView::view("document-a"))
        .unwrap();
    let (last, _) = wait_for(&watch, &workspace, 0);
    // event を取りこぼした状態を作り、snapshot で戻す。
    shared
        .state
        .lock()
        .unwrap()
        .listeners
        .clear();
    let view = SharedView::view("document-b");
    shared.state.lock().unwrap().view = Some(view.clone());
    shared.state.lock().unwrap().revision += 1;
    session.resync().unwrap();
    let (_, view) = wait_for(&watch, &workspace, last);
    assert_eq!(
        view.active_document_id,
        Some(sf_protocol::editor_core::DocumentId::new("document-b"))
    );
    session.close();
}

#[test]
fn resync_ignores_an_older_snapshot() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let watch = SessionViewWatch::new();
    let session =
        SessionViewSession::start(shared.clone(), workspace.clone(), watch.clone()).unwrap();
    shared
        .update(&workspace, SharedView::view("document-a"))
        .unwrap();
    let (last, _) = wait_for(&watch, &workspace, 0);

    // 応答が遅れて古い snapshot が届いた状態を模す。
    {
        let mut state = shared.state.lock().unwrap();
        state.revision = 0;
        state.view = Some(SharedView::view("document-stale"));
    }
    let revision = session.resync().unwrap();
    assert_eq!(revision, 1, "適用済み revision を維持する");
    assert!(
        watch.take_if_changed(&workspace, last).is_none(),
        "古い snapshot で watch を巻き戻さない"
    );
    session.close();
}

#[test]
fn resubscribe_adopts_the_snapshot_of_a_restarted_host() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let watch = SessionViewWatch::new();
    let session =
        SessionViewSession::start(shared.clone(), workspace.clone(), watch.clone()).unwrap();
    shared
        .update(&workspace, SharedView::view("document-a"))
        .unwrap();
    shared
        .update(&workspace, SharedView::view("document-b"))
        .unwrap();
    let (last, _) = wait_for(&watch, &workspace, 0);

    // Host が再起動すると revision は振り直され、適用済み（ここでは 2）より小さくなる。
    shared.restart_with("document-restarted");
    let changed = (0..200)
        .find_map(|_| {
            let changed = watch.take_if_changed(&workspace, last);
            if changed.is_none() {
                std::thread::sleep(Duration::from_millis(10));
            }
            changed
        })
        .expect("再起動後の snapshot が届きません");
    let (_, revision, view) = changed;
    assert_eq!(revision, 1, "Host の新しい系列をそのまま適用する");
    assert_eq!(
        view.active_document_id,
        Some(sf_protocol::editor_core::DocumentId::new(
            "document-restarted"
        ))
    );
    session.close();
}

#[test]
fn failed_update_reports_an_error_and_keeps_the_current_view() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let session = SessionViewSession::start(
        shared.clone(),
        workspace.clone(),
        SessionViewWatch::new(),
    )
    .unwrap();
    session.publish(SharedView::view("document-a")).unwrap();
    shared.set_fail_update(true);
    assert!(session.publish(SharedView::view("document-b")).is_err());
    assert_eq!(
        shared.state.lock().unwrap().view.as_ref().unwrap().active_document_id,
        Some(sf_protocol::editor_core::DocumentId::new("document-a"))
    );
    session.close();
}

#[test]
fn sync_opens_once_per_workspace_and_switches_subscriptions() {
    let shared = Arc::new(SharedView::new());
    let sync = SessionViewSync::new(shared.clone(), SessionViewWatch::new());
    let first = WorkspaceId::new("workspace-1");
    sync.open(&first).unwrap();
    sync.open(&first).unwrap();
    assert_eq!(shared.state.lock().unwrap().subscribed, 1);
    let second = WorkspaceId::new("workspace-2");
    sync.open(&second).unwrap();
    sync.close();
    assert_eq!(shared.state.lock().unwrap().subscribed, 0);
}

#[test]
fn null_view_events_are_not_applied() {
    let workspace = WorkspaceId::new("workspace-1");
    let shared = Arc::new(SharedView::new());
    let writer_watch = SessionViewWatch::new();
    let reader_watch = SessionViewWatch::new();
    let writer = SessionViewSession::start(shared.clone(), workspace.clone(), writer_watch).unwrap();
    let reader = SessionViewSession::start(shared.clone(), workspace.clone(), reader_watch.clone())
        .unwrap();
    writer.publish(SharedView::view("document-a")).unwrap();
    let (last, _) = wait_for(&reader_watch, &workspace, 0);
    // 権限で伏せられた event は連番だけ進み、内容は配られない。
    let event = SessionViewEvent {
        revision: shared.revision() + 1,
        view: None,
    };
    shared.state.lock().unwrap().revision += 1;
    if let Some(listener) = shared.state.lock().unwrap().listeners.first() {
        listener.send(event).unwrap();
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(reader_watch.take_if_changed(&workspace, last).is_none());
    reader.close();
    writer.close();
}
