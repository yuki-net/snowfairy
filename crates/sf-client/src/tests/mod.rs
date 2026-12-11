use super::*;
use sf_protocol::wire::{
    EventBody, ResponseEnvelope, WorkspaceId, WorkspaceListRequest, WorkspaceListResponse,
};

mod events;

#[test]
fn disconnect_fails_pending_requests_without_reusing_identifiers() {
    let mut client = ClientCore::default();
    client.connected().unwrap();
    let (ClientMessage::Request(first), mut receive) = client
        .begin(RequestBody::WorkspaceList(WorkspaceListRequest::default()))
        .unwrap()
    else {
        panic!("request")
    };
    client.disconnect();
    assert!(matches!(
        receive.try_recv(),
        Ok(Some(Err(ClientError::Disconnected)))
    ));
    client.connected().unwrap();
    let (ClientMessage::Request(second), _) = client
        .begin(RequestBody::WorkspaceList(WorkspaceListRequest::default()))
        .unwrap()
    else {
        panic!("request")
    };
    assert_ne!(first.request_id, second.request_id);
    assert_eq!(client.pending.len(), 1);
}

#[test]
fn pending_limit_is_distinct_from_disconnection() {
    let mut client = ClientCore::default();
    client.connected().unwrap();
    let mut replies = Vec::new();
    for _ in 0..MAX_PENDING {
        let (_, reply) = client
            .begin(RequestBody::WorkspaceList(WorkspaceListRequest::default()))
            .unwrap();
        replies.push(reply);
    }
    assert!(matches!(
        client.begin(RequestBody::WorkspaceList(WorkspaceListRequest::default())),
        Err(ClientError::TooManyRequests)
    ));
    assert_ne!(
        ClientError::TooManyRequests.to_string(),
        ClientError::Disconnected.to_string()
    );
}

#[test]
fn response_is_matched_to_request_and_delivered() {
    let mut client = ClientCore::default();
    client.connected().unwrap();
    let (ClientMessage::Request(request), mut receive) = client
        .begin(RequestBody::WorkspaceList(WorkspaceListRequest::default()))
        .unwrap()
    else {
        panic!("request")
    };
    client
        .receive(ServerMessage::Response(ResponseEnvelope {
            request_id: request.request_id,
            body: ResponseBody::WorkspaceList(WorkspaceListResponse { workspaces: vec![] }),
        }))
        .unwrap();
    assert!(matches!(
        receive.try_recv(),
        Ok(Some(Ok(ResponseBody::WorkspaceList(_))))
    ));
}

/// Workspace へ接続する応答を返す。
fn connected_to(client: &mut ClientCore, workspace: &WorkspaceId) {
    let (ClientMessage::Request(request), _reply) = client
        .begin(RequestBody::WorkspaceConnect(
            sf_protocol::wire::WorkspaceConnectRequest {
                workspace_id: workspace.clone(),
            },
        ))
        .unwrap()
    else {
        panic!("request")
    };
    client
        .receive(ServerMessage::Response(ResponseEnvelope {
            request_id: request.request_id,
            body: ResponseBody::WorkspaceConnect(sf_protocol::wire::WorkspaceConnectResponse {
                workspace: sf_protocol::wire::WorkspaceSummary {
                    workspace_id: workspace.clone(),
                    name: workspace.as_str().to_owned(),
                },
                identity: sf_protocol::wire::WorkspaceIdentitySnapshot {
                    workspace_id: workspace.clone(),
                    name: workspace.as_str().to_owned(),
                    root_name: workspace.as_str().to_owned(),
                },
            }),
        }))
        .unwrap();
}

fn workspace_event(workspace: &WorkspaceId, sequence: u64) -> ServerMessage {
    ServerMessage::Event(EventEnvelope {
        event_sequence: EventSequence::new(sequence),
        body: EventBody::WorkspaceChanged {
            workspace_id: workspace.clone(),
        },
    })
}

#[test]
fn reconnecting_to_the_same_workspace_keeps_event_gap_detection() {
    let first = WorkspaceId::try_new("workspace-1").unwrap();
    let mut client = ClientCore::default();
    client.connected().unwrap();
    connected_to(&mut client, &first);
    client.set_watermark(EventSequence::new(100));

    // 同じ Workspace へ接続し直しても系列は続く。欠番は検出したままにする。
    connected_to(&mut client, &first);
    assert!(matches!(
        client.receive(workspace_event(&first, 103)),
        Err(ClientError::EventGap)
    ));
}

#[test]
fn switching_or_reconnecting_after_close_rebases_the_event_sequence() {
    let first = WorkspaceId::try_new("workspace-1").unwrap();
    let other = WorkspaceId::try_new("workspace-2").unwrap();
    let mut client = ClientCore::default();
    client.connected().unwrap();
    connected_to(&mut client, &first);
    client.set_watermark(EventSequence::new(100));

    // 別 Workspace へ切り替えると系列が変わるため、1 から受理する。
    connected_to(&mut client, &other);
    assert!(
        client
            .receive(workspace_event(&other, 1))
            .unwrap()
            .is_some()
    );

    // close 後は同じ Workspace へ戻っても系列が進んでいる可能性があるため取り直す。
    let (ClientMessage::Request(request), _reply) = client
        .begin(RequestBody::WorkspaceClose(
            sf_protocol::wire::WorkspaceCloseRequest {
                workspace_id: other.clone(),
            },
        ))
        .unwrap()
    else {
        panic!("request")
    };
    client
        .receive(ServerMessage::Response(ResponseEnvelope {
            request_id: request.request_id,
            body: ResponseBody::WorkspaceClose(sf_protocol::wire::WorkspaceCloseResponse {
                workspace_id: other.clone(),
            }),
        }))
        .unwrap();
    connected_to(&mut client, &other);
    assert!(
        client
            .receive(workspace_event(&other, 9))
            .unwrap()
            .is_some()
    );
}

/// 応答（制御 stream）と event（イベント stream）の順序は保証されない。Workspace 切替の
/// 直後に旧 Workspace の event が届いても、新 Workspace の連番を進めたり欠落と誤認しない。
#[test]
fn event_from_another_workspace_does_not_move_the_sequence() {
    let first = WorkspaceId::try_new("workspace-1").unwrap();
    let other = WorkspaceId::try_new("workspace-2").unwrap();
    let mut client = ClientCore::default();
    client.connected().unwrap();
    connected_to(&mut client, &first);
    client.set_watermark(EventSequence::new(100));

    // 切替直後に旧 Workspace の event が遅れて届く。
    connected_to(&mut client, &other);
    assert!(
        client
            .receive(workspace_event(&first, 101))
            .unwrap()
            .is_none(),
        "stale workspace event must be dropped"
    );
    assert_eq!(client.watermark(), None, "watermark must not advance");

    // 新 Workspace の連番はそのまま受理する。
    assert!(
        client
            .receive(workspace_event(&other, 1))
            .unwrap()
            .is_some()
    );
}
