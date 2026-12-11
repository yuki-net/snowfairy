use super::*;

pub(super) fn set_session(session: &Arc<Mutex<Option<SessionId>>>, session_id: &SessionId) {
    if let Ok(mut current) = session.lock() {
        *current = Some(session_id.clone());
    }
}

pub(super) fn clear_session(session: &Arc<Mutex<Option<SessionId>>>) {
    if let Ok(mut current) = session.lock() {
        *current = None;
    }
}

pub(super) fn fail_connection(
    socket: &mut Option<QuicClient>,
    core: &mut ClientCore,
    session: &Arc<Mutex<Option<SessionId>>>,
) {
    if let Some(client) = socket.take() {
        // 送信失敗後の stream を再利用しない。close packet は次回接続で置き換わる。
        drop(client);
    }
    core.disconnect();
    clear_session(session);
}

pub(super) fn apply_frame(
    message: Option<Result<BytesMut, std::io::Error>>,
    core: &mut ClientCore,
    subscribers: &mut Vec<mpsc::SyncSender<EventEnvelope>>,
) -> bool {
    let Some(Ok(bytes)) = message else {
        return false;
    };
    let Ok(message) = serde_json::from_slice::<ServerMessage>(&bytes) else {
        return false;
    };
    match core.receive(message) {
        Ok(Some(event)) => {
            publish(subscribers, event);
            true
        }
        Ok(None) => true,
        Err(_) => false,
    }
}

pub(super) async fn close(socket: &mut Option<QuicClient>) {
    if let Some(client) = socket.take() {
        client.shutdown().await;
    }
}

pub(super) async fn restore(
    config: &QuicConnectionConfig,
    core: &mut ClientCore,
    subscribers: &mut Vec<mpsc::SyncSender<EventEnvelope>>,
) -> Result<Restored, ConnectionError> {
    timeout(
        Duration::from_secs(30),
        restore_inner(config, core, subscribers),
    )
    .await
    .unwrap_or(Err(ConnectionError::Unavailable))
}

async fn restore_inner(
    config: &QuicConnectionConfig,
    core: &mut ClientCore,
    subscribers: &mut Vec<mpsc::SyncSender<EventEnvelope>>,
) -> Result<Restored, ConnectionError> {
    let (mut client, hello) = config.authenticate().await?;
    let session_id = hello.session_id.clone();
    core.connected()?;
    // Host の認証応答を優先し、指定も応答も無い場合だけ一覧の先頭を使う。
    let workspace = match hello
        .workspace_id
        .clone()
        .or_else(|| config.workspace_id.clone())
    {
        Some(workspace) => workspace,
        None => {
            let list = exchange(
                &mut client,
                RequestBody::WorkspaceList(WorkspaceListRequest::default()),
                core,
                subscribers,
            )
            .await?;
            match list {
                ResponseBody::WorkspaceList(list) => list
                    .workspaces
                    .first()
                    .map(|workspace| workspace.workspace_id.clone())
                    .ok_or_else(|| {
                        ConnectionError::Connection(
                            "HostにWorkspaceが登録されていません".to_owned(),
                        )
                    })?,
                _ => {
                    return Err(ConnectionError::Connection(
                        "Workspace一覧を取得できません".to_owned(),
                    ));
                }
            }
        }
    };
    let connected = exchange(
        &mut client,
        RequestBody::WorkspaceConnect(WorkspaceConnectRequest {
            workspace_id: workspace.clone(),
        }),
        core,
        subscribers,
    )
    .await?;
    if !matches!(connected, ResponseBody::WorkspaceConnect(_)) {
        return Err(ConnectionError::Connection(
            "Workspace接続が拒否されました".to_owned(),
        ));
    }
    // 再接続時は資源への attachment を復元する。更新要求の再送はしない。
    let snapshot = exchange(
        &mut client,
        RequestBody::SnapshotResync(SnapshotRequest {
            workspace_id: workspace.clone(),
            reason: SnapshotReason::Reconnect,
        }),
        core,
        subscribers,
    )
    .await?;
    let recovery = match snapshot {
        ResponseBody::SnapshotResync(response) => Some(EventEnvelope {
            event_sequence: response.snapshot.event_watermark,
            body: EventBody::SnapshotRequired {
                workspace_id: workspace.clone(),
                reason: SnapshotReason::Reconnect,
            },
        }),
        _ => {
            return Err(ConnectionError::Connection(
                "snapshot取得が拒否されました".to_owned(),
            ));
        }
    };
    Ok(Restored {
        client,
        workspace,
        session_id,
        recovery,
    })
}

pub(super) fn publish_recovery(
    subscribers: &mut Vec<mpsc::SyncSender<EventEnvelope>>,
    recovery: Option<EventEnvelope>,
) {
    if let Some(event) = recovery {
        publish(subscribers, event);
    }
}

fn publish(subscribers: &mut Vec<mpsc::SyncSender<EventEnvelope>>, event: EventEnvelope) {
    // 欠落時は receiver を切断し、既存の snapshot 復旧へ移行させる。
    subscribers.retain(|sender| sender.try_send(event.clone()).is_ok());
}

pub(super) async fn exchange(
    client: &mut QuicClient,
    body: RequestBody,
    core: &mut ClientCore,
    subscribers: &mut Vec<mpsc::SyncSender<EventEnvelope>>,
) -> Result<ResponseBody, ConnectionError> {
    let (request, mut reply) = core.begin(body)?;
    let result = timeout(Duration::from_secs(35), async {
        client
            .send(&request)
            .await
            .map_err(|error| ConnectionError::Connection(error.to_string()))?;
        loop {
            let (control, bulk) = client.readers();
            let message = tokio::select! {
                message = control.next() => message,
                message = bulk.next() => message,
            };
            let Some(Ok(bytes)) = message else {
                return Err(ConnectionError::Connection(
                    "Host接続が終了しました".to_owned(),
                ));
            };
            let message = serde_json::from_slice::<ServerMessage>(&bytes)
                .map_err(|_| ConnectionError::Connection("Host応答の形式が不正です".to_owned()))?;
            if let Some(event) = core.receive(message)? {
                publish(subscribers, event);
            }
            match reply.try_recv() {
                Ok(Some(Ok(body))) => {
                    return Ok(body);
                }
                Ok(None) => {}
                _ => return Err(ConnectionError::Unavailable),
            }
        }
    })
    .await;
    result.unwrap_or(Err(ConnectionError::Unavailable))
}

impl From<crate::ClientError> for ConnectionError {
    fn from(error: crate::ClientError) -> Self {
        match error {
            crate::ClientError::Disconnected => ConnectionError::Unavailable,
            other => ConnectionError::Connection(other.to_string()),
        }
    }
}
