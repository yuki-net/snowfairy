use super::*;

#[test]
fn event_gap_fails_pending_requests_and_disconnects() {
    let mut client = ClientCore::default();
    client.connected().unwrap();
    client.set_watermark(EventSequence::new(3));
    let (_, mut receive) = client
        .begin(RequestBody::WorkspaceList(WorkspaceListRequest::default()))
        .unwrap();
    let event = EventEnvelope {
        event_sequence: EventSequence::new(5),
        body: EventBody::WorkspaceChanged {
            workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
        },
    };
    assert!(matches!(
        client.receive(ServerMessage::Event(event)),
        Err(ClientError::EventGap)
    ));
    assert!(matches!(
        receive.try_recv(),
        Ok(Some(Err(ClientError::Disconnected)))
    ));
}

#[test]
fn snapshot_watermark_is_installed_before_the_waiter_is_polled() {
    use sf_protocol::wire::{
        SnapshotReason, SnapshotRequest, SnapshotResponse, WorkspaceSnapshot, WorkspaceSummary,
    };

    let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
    let mut client = ClientCore::default();
    client.connected().unwrap();
    let (ClientMessage::Request(request), _unpolled_reply) = client
        .begin(RequestBody::SnapshotResync(SnapshotRequest {
            workspace_id: workspace_id.clone(),
            reason: SnapshotReason::Initial,
        }))
        .unwrap()
    else {
        panic!("request")
    };
    client
        .receive(ServerMessage::Response(ResponseEnvelope {
            request_id: request.request_id,
            body: ResponseBody::SnapshotResync(SnapshotResponse {
                snapshot: WorkspaceSnapshot {
                    event_watermark: EventSequence::new(5),
                    workspace: WorkspaceSummary {
                        workspace_id: workspace_id.clone(),
                        name: "test".into(),
                    },
                    documents: vec![],
                },
            }),
        }))
        .unwrap();
    let event = |sequence| {
        ServerMessage::Event(EventEnvelope {
            event_sequence: EventSequence::new(sequence),
            body: EventBody::WorkspaceChanged {
                workspace_id: workspace_id.clone(),
            },
        })
    };
    assert!(client.receive(event(5)).unwrap().is_none());
    assert!(client.receive(event(6)).unwrap().is_some());
}

#[test]
fn extension_event_is_tracked_like_any_other_event() {
    use sf_protocol::wire::{ExtensionEventPayload, HostExtensionEventRequest};

    let workspace = WorkspaceId::try_new("workspace-1").unwrap();
    let mut client = ClientCore::default();
    client.connected().unwrap();
    connected_to(&mut client, &workspace);

    let publish = |client: &mut ClientCore| {
        client
            .begin(RequestBody::HostExtensionEvent(HostExtensionEventRequest {
                workspace_id: workspace.clone(),
                extension_id: "dev.example.git".into(),
                topic: "status.changed".into(),
                payload: ExtensionEventPayload::try_new(serde_json::json!({"branch":"main"}))
                    .unwrap(),
            }))
            .unwrap()
    };
    let (ClientMessage::Request(sent), mut reply) = publish(&mut client) else {
        panic!("request")
    };
    client
        .receive(ServerMessage::Response(ResponseEnvelope {
            request_id: sent.request_id.clone(),
            body: ResponseBody::HostExtensionEvent(sf_protocol::wire::HostExtensionEventResponse {
                workspace_id: workspace.clone(),
                extension_id: "dev.example.git".into(),
                topic: "status.changed".into(),
                event_sequence: sf_protocol::wire::EventSequence::new(1),
            }),
        }))
        .unwrap();
    assert!(matches!(
        reply.try_recv(),
        Ok(Some(Ok(ResponseBody::HostExtensionEvent(_))))
    ));

    // extension.event は他の event と同じ連番系列で届き、欠落も検出する。
    let event = |sequence: u64| {
        ServerMessage::Event(EventEnvelope {
            event_sequence: EventSequence::new(sequence),
            body: EventBody::ExtensionEvent {
                workspace_id: sf_protocol::wire::WorkspaceId::try_new("workspace-1").unwrap(),
                extension_id: "dev.example.git".into(),
                topic: "status.changed".into(),
                payload: ExtensionEventPayload::try_new(serde_json::json!({"branch":"main"}))
                    .unwrap(),
            },
        })
    };
    let received = client.receive(event(2)).unwrap().expect("event を返す");
    assert!(matches!(received.body, EventBody::ExtensionEvent { .. }));
    assert!(matches!(
        client.receive(event(4)),
        Err(ClientError::EventGap)
    ));
}

#[test]
fn snapshot_for_another_workspace_is_rejected_before_advancing_watermark() {
    use sf_protocol::wire::{
        SnapshotReason, SnapshotRequest, SnapshotResponse, WorkspaceSnapshot, WorkspaceSummary,
    };
    let mut client = ClientCore::default();
    client.connected().unwrap();
    let (ClientMessage::Request(request), mut reply) = client
        .begin(RequestBody::SnapshotResync(SnapshotRequest {
            workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
            reason: SnapshotReason::Initial,
        }))
        .unwrap()
    else {
        panic!("request")
    };
    let result = client.receive(ServerMessage::Response(ResponseEnvelope {
        request_id: request.request_id,
        body: ResponseBody::SnapshotResync(SnapshotResponse {
            snapshot: WorkspaceSnapshot {
                event_watermark: EventSequence::new(500),
                workspace: WorkspaceSummary {
                    workspace_id: WorkspaceId::try_new("workspace-2").unwrap(),
                    name: "other".into(),
                },
                documents: vec![],
            },
        }),
    }));
    assert!(matches!(result, Err(ClientError::Protocol)));
    assert!(matches!(
        reply.try_recv(),
        Ok(Some(Err(ClientError::Protocol)))
    ));
    assert!(client.event_sequence.is_none());
}
