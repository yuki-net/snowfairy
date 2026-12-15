//! QUIC と WebSocket が共有する接続ループ。
//!
//! 認証・要求処理・イベント配信は transport に依存しない。transport ごとに違うのは
//! `RemoteSocket` の読み書きと idle の扱いだけで、Session の扱いは共通にする。

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant as StdInstant},
};

use sf_protocol::wire::{
    ClientMessage, ErrorCode, EventEnvelope, INTERNAL, PROTOCOL_ERROR, ProtocolError, ResponseBody,
    ResponseEnvelope, ServerMessage, UNAUTHORIZED,
};
use tokio::time::{Instant as TokioInstant, timeout};

use crate::{
    RemoteEventReceiver, RemoteLimits, RemoteRequestHandler,
    adapter::socket::{Outgoing, RemoteSocket},
    model::protocol_error::protocol_error,
    model::rate_limit::AuthenticationAttemptLimiter,
    service::session::{ConnectionSession, SharedRemoteAuth},
};

/// 同時接続の上限。transport ごとに同じ値を使う。
pub(crate) const MAX_CONNECTIONS: usize = 128;

/// 待受ごとの接続数。
///
/// 認証前の接続も数える。待受を閉じてよいかは「その待受経由の接続が無いか」で決め、
/// 認証済み Session の有無に依存させない（閉じると接続中の Session が切れる）。
#[derive(Clone, Default)]
pub(crate) struct ActiveConnections(Arc<AtomicUsize>);

impl ActiveConnections {
    pub(crate) fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// 接続を 1 本数え、戻り値の drop で減らす。
    pub(crate) fn acquire(&self) -> ActiveConnection {
        self.0.fetch_add(1, Ordering::Relaxed);
        ActiveConnection(Arc::clone(&self.0))
    }
}

/// 数えた接続 1 本。接続 task と一緒に drop する。
pub(crate) struct ActiveConnection(Arc<AtomicUsize>);

impl Drop for ActiveConnection {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// 接続ごとの認証・認可・イベント配信の状態。
#[derive(Clone)]
pub(crate) struct EndpointState {
    pub(crate) auth: SharedRemoteAuth,
    pub(crate) handler: Arc<dyn RemoteRequestHandler>,
    pub(crate) limits: RemoteLimits,
    pub(crate) authentication_attempts: AuthenticationAttemptLimiter,
}

impl EndpointState {
    pub(crate) fn new(
        auth: SharedRemoteAuth,
        handler: Arc<dyn RemoteRequestHandler>,
        limits: RemoteLimits,
    ) -> Self {
        Self {
            auth,
            handler,
            limits,
            authentication_attempts: AuthenticationAttemptLimiter::new(
                limits.authentication_rate_limit(),
            ),
        }
    }
}

/// wire の frame を読む codec。受信 frame の上限は message 上限と揃える。
mod session_loop;

pub(crate) use session_loop::handle_socket;

pub(crate) fn codec(limits: RemoteLimits) -> tokio_util::codec::length_delimited::Builder {
    let mut builder = tokio_util::codec::LengthDelimitedCodec::builder();
    builder.max_frame_length(limits.max_message_size().bytes());
    builder
}

enum ConnectionInput {
    Message(String),
    Event(EventEnvelope),
    SocketClosed,
    EventsClosed,
    Timeout,
}

fn subscription_error(message: &ServerMessage) -> ServerMessage {
    let request_id = match message {
        ServerMessage::Response(response) => response.request_id.clone(),
        _ => return protocol_error(INTERNAL),
    };
    ServerMessage::Response(ResponseEnvelope {
        request_id,
        body: ResponseBody::Error(ProtocolError::new(
            ErrorCode::try_new(INTERNAL).expect("built-in error code must be valid"),
        )),
    })
}

async fn send_message(
    socket: &mut RemoteSocket,
    message: ServerMessage,
    send_timeout: Duration,
) -> Result<(), ()> {
    let json = serde_json::to_string(&message).map_err(|_| ())?;
    timeout(send_timeout, socket.send(Outgoing::Text(json)))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}

async fn close_socket(
    socket: &mut RemoteSocket,
    _reason: &'static str,
    send_timeout: Duration,
) -> Result<(), ()> {
    timeout(send_timeout, socket.send(Outgoing::Close))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}

struct ConnectionGuard {
    session: ConnectionSession,
    auth: SharedRemoteAuth,
    handler: Arc<dyn RemoteRequestHandler>,
}

impl ConnectionGuard {
    fn new(
        session: ConnectionSession,
        auth: SharedRemoteAuth,
        handler: Arc<dyn RemoteRequestHandler>,
    ) -> Self {
        Self {
            session,
            auth,
            handler,
        }
    }

    fn disconnect(&mut self) {
        self.session.disconnect(&self.auth, self.handler.as_ref());
    }
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.disconnect();
    }
}
