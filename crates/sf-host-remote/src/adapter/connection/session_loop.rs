use super::*;

/// 1 接続を Session として処理する。返り値は接続が終了した理由を持たない。
pub(crate) async fn handle_socket(
    mut socket: RemoteSocket,
    state: EndpointState,
    peer: SocketAddr,
) {
    let mut connection = ConnectionGuard::new(
        ConnectionSession::new(),
        state.auth.clone(),
        state.handler.clone(),
    );
    let authentication_deadline =
        TokioInstant::now() + state.limits.authentication_timeout().duration();
    let mut idle_deadline = TokioInstant::now() + state.limits.idle_timeout().duration();
    let mut events: Option<RemoteEventReceiver> = None;

    loop {
        // 購読中の QUIC は transport 層の idle timeout に任せる。WebSocket は
        // transport が idle を判定しないため、常にここで監視する。
        let transport_managed_idle = events.is_some() && socket.manages_idle();
        let deadline = if !connection.session.is_authenticated() {
            Some(authentication_deadline)
        } else if transport_managed_idle {
            None
        } else {
            Some(idle_deadline)
        };
        let deadline_elapsed = async {
            match deadline {
                Some(deadline) => tokio::time::sleep_until(deadline).await,
                None => std::future::pending().await,
            }
        };
        let incoming = if let Some(events) = events.as_mut() {
            tokio::select! {
                biased;
                received = socket.recv() => match received {
                    Some(Ok(message)) => ConnectionInput::Message(message),
                    Some(Err(_)) | None => ConnectionInput::SocketClosed,
                },
                event = events.recv() => match event {
                    Some(event) => ConnectionInput::Event(event),
                    None => ConnectionInput::EventsClosed,
                },
                _ = deadline_elapsed => ConnectionInput::Timeout,
            }
        } else {
            tokio::select! {
                received = socket.recv() => match received {
                    Some(Ok(message)) => ConnectionInput::Message(message),
                    Some(Err(_)) | None => ConnectionInput::SocketClosed,
                },
                _ = deadline_elapsed => ConnectionInput::Timeout,
            }
        };
        let message = match incoming {
            ConnectionInput::Message(message) => {
                idle_deadline = TokioInstant::now() + state.limits.idle_timeout().duration();
                message
            }
            ConnectionInput::Event(event) => {
                let authorized = connection.session.grant().is_some_and(|grant| {
                    state
                        .auth
                        .lock()
                        .is_ok_and(|auth| auth.require_active_session(grant).is_ok())
                });
                if !authorized {
                    let _ = send_message(
                        &mut socket,
                        protocol_error(UNAUTHORIZED),
                        state.limits.request_timeout().duration(),
                    )
                    .await;
                    let _ = close_socket(
                        &mut socket,
                        "session expired or revoked",
                        state.limits.request_timeout().duration(),
                    )
                    .await;
                    break;
                }
                // イベントは高頻度データ用 stream に集約し、応答との追い越しで
                // event 連番が欠落しないようにする。制御 stream は要求応答だけを運ぶ。
                if socket.send_bulk(&ServerMessage::Event(event)).is_err() {
                    // 送信待ちが上限に達した。snapshot 復帰へ委ねる。
                    break;
                }
                // event 送信も活動とみなす。
                idle_deadline = TokioInstant::now() + state.limits.idle_timeout().duration();
                continue;
            }
            ConnectionInput::SocketClosed => break,
            ConnectionInput::EventsClosed => {
                let _ = close_socket(
                    &mut socket,
                    "event stream lagged; reconnect and request snapshot",
                    state.limits.request_timeout().duration(),
                )
                .await;
                break;
            }
            ConnectionInput::Timeout => {
                if !connection.session.is_authenticated() {
                    state
                        .authentication_attempts
                        .record_failure(peer.ip(), StdInstant::now());
                    let _ = send_message(
                        &mut socket,
                        protocol_error(UNAUTHORIZED),
                        state.limits.request_timeout().duration(),
                    )
                    .await;
                }
                let _ = close_socket(
                    &mut socket,
                    "connection timeout",
                    state.limits.request_timeout().duration(),
                )
                .await;
                break;
            }
        };

        let client_message = match serde_json::from_str::<ClientMessage>(&message) {
            Ok(message) => message,
            Err(_) => {
                if !connection.session.is_authenticated() {
                    state
                        .authentication_attempts
                        .record_failure(peer.ip(), StdInstant::now());
                }
                let _ = send_message(
                    &mut socket,
                    protocol_error(PROTOCOL_ERROR),
                    state.limits.request_timeout().duration(),
                )
                .await;
                let _ = close_socket(
                    &mut socket,
                    "invalid protocol message",
                    state.limits.request_timeout().duration(),
                )
                .await;
                break;
            }
        };

        let was_authenticated = connection.session.is_authenticated();
        let mut reply = connection
            .session
            .receive(
                client_message,
                &state.auth,
                state.handler.as_ref(),
                state.limits.request_timeout().duration(),
            )
            .await;
        if !was_authenticated && connection.session.is_authenticated() {
            state.authentication_attempts.record_success(peer.ip());
            idle_deadline = TokioInstant::now() + state.limits.idle_timeout().duration();
        } else if !was_authenticated && reply.close {
            state
                .authentication_attempts
                .record_failure(peer.ip(), StdInstant::now());
        }
        if matches!(
            &reply.message,
            ServerMessage::Response(ResponseEnvelope {
                body: ResponseBody::WorkspaceConnect(_),
                ..
            })
        ) {
            let grant = connection
                .session
                .grant()
                .expect("workspace response requires an authenticated session")
                .clone();
            match timeout(
                state.limits.request_timeout().duration(),
                state.handler.subscribe(grant),
            )
            .await
            {
                Ok(Ok(receiver)) => events = receiver,
                Ok(Err(_)) | Err(_) => {
                    reply.message = subscription_error(&reply.message);
                    reply.close = true;
                }
            }
        } else if matches!(
            &reply.message,
            ServerMessage::Response(ResponseEnvelope {
                body: ResponseBody::WorkspaceClose(_),
                ..
            })
        ) {
            // `workspace.close` は Session を終了させない。購読だけを外し、次の
            // `workspace.connect` で張り直す。event 連番は Workspace ごとに独立して
            // いるため、Client 側も connect で系列を切り替える。
            events = None;
        }
        if send_message(
            &mut socket,
            reply.message,
            state.limits.request_timeout().duration(),
        )
        .await
        .is_err()
        {
            break;
        }
        if reply.close {
            let _ = close_socket(
                &mut socket,
                "request rejected",
                state.limits.request_timeout().duration(),
            )
            .await;
            break;
        }
    }

    connection.disconnect();
}
