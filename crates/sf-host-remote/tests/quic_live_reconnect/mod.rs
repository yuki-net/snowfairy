use super::*;
use sf_app_core::AsyncHostConnection;

/// 再接続の restore を遅らせ、取消し済み要求が送信されないことを確かめる handler。
struct DelayedRestoreHandler {
    workspace: WorkspaceId,
    close_requests: Arc<AtomicUsize>,
    connects: tokio::sync::watch::Sender<u32>,
    delay_next_connect: Arc<AtomicBool>,
    release_restore: Arc<tokio::sync::Notify>,
}

impl RemoteRequestHandler for DelayedRestoreHandler {
    fn handle(&self, _: SessionGrant, request: RequestEnvelope) -> RemoteResponseFuture<'_> {
        let workspace = self.workspace.clone();
        let close_requests = self.close_requests.clone();
        let connects = self.connects.clone();
        let delay_next_connect = self.delay_next_connect.clone();
        let release_restore = self.release_restore.clone();
        Box::pin(async move {
            let request_id = request.request_id;
            let summary = WorkspaceSummary {
                workspace_id: workspace.clone(),
                name: "delayed".to_owned(),
            };
            let body = match request.body {
                RequestBody::WorkspaceConnect(_) => {
                    connects.send_modify(|count| *count += 1);
                    if delay_next_connect.swap(false, Ordering::AcqRel) {
                        // Test が取消しを終えるまで restore を止める。
                        release_restore.notified().await;
                    }
                    ResponseBody::WorkspaceConnect(WorkspaceConnectResponse {
                        workspace: summary.clone(),
                        identity: WorkspaceIdentitySnapshot {
                            workspace_id: workspace.clone(),
                            name: summary.name.clone(),
                            root_name: summary.name.clone(),
                        },
                    })
                }
                RequestBody::SnapshotResync(_) => ResponseBody::SnapshotResync(SnapshotResponse {
                    snapshot: WorkspaceSnapshot {
                        event_watermark: EventSequence::new(0),
                        workspace: summary,
                        documents: Vec::new(),
                    },
                }),
                RequestBody::WorkspaceClose(_) => {
                    close_requests.fetch_add(1, Ordering::AcqRel);
                    ResponseBody::WorkspaceClose(WorkspaceCloseResponse {
                        workspace_id: workspace,
                    })
                }
                _ => ResponseBody::WorkspaceList(WorkspaceListResponse {
                    workspaces: vec![summary],
                }),
            };
            ResponseEnvelope { request_id, body }
        })
    }
}

/// restore 中に取消された要求は送信せず、同じ接続を使い続ける。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_request_is_not_sent_after_restore() {
    let live = live_setup();
    let close_requests = Arc::new(AtomicUsize::new(0));
    let delay_next_connect = Arc::new(AtomicBool::new(false));
    let release_restore = Arc::new(tokio::sync::Notify::new());
    let (connects, mut connect_watch) = tokio::sync::watch::channel(0u32);
    let server = QuicServer::bind(
        "127.0.0.1:0".parse().unwrap(),
        live.tls.clone(),
        live.auth.clone(),
        Arc::new(DelayedRestoreHandler {
            workspace: live.workspace.clone(),
            close_requests: close_requests.clone(),
            connects,
            delay_next_connect: delay_next_connect.clone(),
            release_restore: release_restore.clone(),
        }),
        RemoteLimits::default(),
    )
    .await
    .unwrap();
    let address = server.listening_address().unwrap();
    let token = live
        .auth
        .lock()
        .unwrap()
        .begin_pairing(live.workspace.clone())
        .unwrap();
    let config = QuicConnectionConfig::pair(
        address,
        "localhost".to_owned(),
        live.cert.clone(),
        hello("cancelled-restore"),
        Some(live.workspace.clone()),
        token.secret_bytes(),
    )
    .await
    .unwrap();
    let connection = QuicConnection::connect(config).unwrap();
    connection.disconnect().unwrap();
    delay_next_connect.store(true, Ordering::Release);

    // restore の WorkspaceConnect が始まるまで待ってから要求を破棄する。
    let request_connection = connection.clone();
    let request = tokio::spawn(async move {
        AsyncHostConnection::request(
            &request_connection,
            RequestBody::WorkspaceClose(WorkspaceCloseRequest {
                workspace_id: live.workspace.clone(),
            }),
        )
        .await
    });
    tokio::time::timeout(
        Duration::from_secs(5),
        connect_watch.wait_for(|count| *count >= 2),
    )
    .await
    .expect("restore did not start")
    .expect("connect counter closed");
    request.abort();
    let _ = request.await;
    release_restore.notify_one();

    // 同じ接続のまま WorkspaceList が通り、再接続が増えていないことを確認する。
    assert!(matches!(
        connection
            .request(RequestBody::WorkspaceList(WorkspaceListRequest::default()))
            .unwrap(),
        ResponseBody::WorkspaceList(_)
    ));
    assert_eq!(*connect_watch.borrow(), 2, "接続が作り直されています");
    assert_eq!(close_requests.load(Ordering::Acquire), 0);
    server.shutdown().await;
}
