use super::*;

#[test]
fn disconnect_cancels_an_in_flight_search() {
    let (started, started_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let (service, session) = service_with_search(Some(Arc::new(BlockingSearch {
        started,
        release: Mutex::new(release_rx),
    })));
    let workspace_id = session.workspace_id.clone();
    dispatch(
        &service,
        &session,
        1,
        RequestBody::WorkspaceConnect(WorkspaceConnectRequest {
            workspace_id: workspace_id.clone(),
        }),
    );

    let search_service = service.clone();
    let search_session = session.clone();
    let search = thread::spawn(move || {
        dispatch(
            &search_service,
            &search_session,
            2,
            RequestBody::WorkspaceSearch(WorkspaceSearchRequest {
                workspace_id,
                query: "needle".to_owned(),
            }),
        )
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("search must start");

    service.disconnect(session.session_id.clone()).unwrap();
    let (done, done_rx) = mpsc::channel();
    let waiter = thread::spawn(move || {
        let _ = done.send(search.join().unwrap());
    });
    let result = done_rx.recv_timeout(Duration::from_secs(2));
    let _ = release.send(());
    waiter.join().unwrap();

    assert!(
        result.is_ok(),
        "disconnect must cancel the in-flight search without waiting for release"
    );
    assert!(matches!(result.unwrap(), ResponseBody::WorkspaceSearch(_)));
}
