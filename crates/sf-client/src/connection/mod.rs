//! Host へ接続する Client 側の処理。
//!
//! 要求の照合は [`crate::ClientCore`] が持ち、この module は QUIC transport の寿命・
//! 再接続・購読配布を受け持つ。Host の runtime 型には依存しない。

mod config;
mod credential;
mod quic;
mod session;
#[cfg(test)]
mod tests;

pub use config::QuicConnectionConfig;
pub use credential::{CredentialHandle, SECRET_BYTES};
pub use quic::{ClientLimits, QuicClient};

use std::{
    fmt,
    net::SocketAddr,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

use rustls::pki_types::CertificateDer;
use sf_protocol::wire::{
    AuthRequest, CURRENT_PROTOCOL, ClientMessage, EventEnvelope, HelloRequest, HelloResponse,
    RequestBody, ResponseBody, ServerMessage, SessionId, WorkspaceId,
};
use sha2::{Digest, Sha256};

/// Client 側の接続処理が返す失敗。Host の runtime の error 型とは分離する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionError {
    /// 接続が無い、または要求の待ち時間を過ぎた。
    Unavailable,
    /// transport の失敗。再接続で回復し得る。
    Connection(String),
    /// 認証拒否。一時切断として自動再接続しない。
    Rejected(String),
}

impl fmt::Display for ConnectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("Hostに接続されていません"),
            Self::Connection(detail) | Self::Rejected(detail) => formatter.write_str(detail),
        }
    }
}

impl std::error::Error for ConnectionError {}

fn authentication_error(code: &str) -> String {
    match code {
        sf_protocol::wire::CREDENTIAL_EXPIRED => {
            "credentialの有効期限が切れています。再ペアリングしてください".to_owned()
        }
        sf_protocol::wire::WORKSPACE_MISMATCH => {
            "指定したWorkspaceは、このcredentialの接続先ではありません".to_owned()
        }
        sf_protocol::wire::WORKSPACE_UNAVAILABLE => {
            "指定したWorkspaceはHostに登録されていません".to_owned()
        }
        sf_protocol::wire::HOST_MISMATCH => "保存しているcredentialは別のHostのものです".to_owned(),
        other => format!("Hostの認証が拒否されました: {other}"),
    }
}

/// 同期 port の呼出元は Desktop の機能 worker。UI thread から呼ばない。
/// socket・購読の寿命はこの worker だけが所有し、Drop で PTY を終了しない。
#[derive(Clone)]
pub struct QuicConnection {
    inner: Arc<ConnectionInner>,
}

struct ConnectionInner {
    workspace: WorkspaceId,
    /// 認証済み Session。再接続のたびに Host が新しい ID を返す。
    session: Arc<Mutex<Option<SessionId>>>,
    sender: tokio::sync::mpsc::Sender<Command>,
}

enum Command {
    Request(RequestBody, std::time::Instant, RequestReply),
    Subscribe(mpsc::SyncSender<mpsc::Receiver<EventEnvelope>>),
    Disconnect(mpsc::SyncSender<()>),
}

enum RequestReply {
    Sync(mpsc::SyncSender<Result<ResponseBody, ConnectionError>>),
    Async(tokio::sync::oneshot::Sender<Result<ResponseBody, ConnectionError>>),
}

impl RequestReply {
    fn is_cancelled(&self) -> bool {
        match self {
            Self::Sync(_) => false,
            Self::Async(sender) => sender.is_closed(),
        }
    }

    fn send(self, result: Result<ResponseBody, ConnectionError>) {
        match self {
            Self::Sync(sender) => {
                let _ = sender.send(result);
            }
            Self::Async(sender) => {
                let _ = sender.send(result);
            }
        }
    }
}

impl QuicConnection {
    pub fn connect(config: QuicConnectionConfig) -> Result<Self, ConnectionError> {
        let (sender, receiver) = tokio::sync::mpsc::channel(32);
        let (started_tx, started_rx) = mpsc::sync_channel(1);
        let session = Arc::new(Mutex::new(None));
        let run_session = session.clone();
        thread::Builder::new()
            .name("snowfairy-quic-client".to_owned())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ =
                            started_tx.send(Err(ConnectionError::Connection(error.to_string())));
                        return;
                    }
                };
                runtime.block_on(session::run(config, receiver, started_tx, run_session));
            })
            .map_err(|error| ConnectionError::Connection(error.to_string()))?;
        match started_rx.recv_timeout(Duration::from_secs(45)) {
            Ok(Ok(workspace)) => Ok(Self {
                inner: Arc::new(ConnectionInner {
                    workspace,
                    session,
                    sender,
                }),
            }),
            Ok(Err(error)) => Err(error),
            _ => Err(ConnectionError::Connection(
                "接続開始がtimeoutしました".to_owned(),
            )),
        }
    }

    pub fn workspace_id(&self) -> &WorkspaceId {
        &self.inner.workspace
    }

    /// 現在の接続で認証済みの Session ID。再接続後は新しい ID になる。
    pub fn session_id(&self) -> Option<SessionId> {
        self.inner
            .session
            .lock()
            .ok()
            .and_then(|session| session.clone())
    }

    pub fn request(&self, body: RequestBody) -> Result<ResponseBody, ConnectionError> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.inner
            .sender
            .try_send(Command::Request(
                body,
                std::time::Instant::now() + Duration::from_secs(70),
                RequestReply::Sync(sender),
            ))
            .map_err(|_| ConnectionError::Unavailable)?;
        receiver
            .recv_timeout(Duration::from_secs(75))
            .map_err(|_| ConnectionError::Unavailable)?
    }

    /// 接続ごとの購読を作る。同じ接続の全購読へイベントを一斉に配る。
    pub fn subscribe(&self) -> Result<mpsc::Receiver<EventEnvelope>, ConnectionError> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.inner
            .sender
            .try_send(Command::Subscribe(sender))
            .map_err(|_| ConnectionError::Unavailable)?;
        receiver
            .recv_timeout(Duration::from_secs(75))
            .map_err(|_| ConnectionError::Unavailable)
    }

    /// 接続だけを落とす。次の操作で同じ credential を使って再認証する。
    pub fn disconnect(&self) -> Result<(), ConnectionError> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.inner
            .sender
            .try_send(Command::Disconnect(sender))
            .map_err(|_| ConnectionError::Unavailable)?;
        receiver
            .recv_timeout(Duration::from_secs(75))
            .map_err(|_| ConnectionError::Unavailable)
    }
}

impl crate::AsyncHostConnection for QuicConnection {
    async fn request(&self, body: RequestBody) -> Result<ResponseBody, String> {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        self.inner
            .sender
            .try_send(Command::Request(
                body,
                std::time::Instant::now() + Duration::from_secs(70),
                RequestReply::Async(sender),
            ))
            .map_err(|_| "Clientの処理待ちが上限に達したか接続が終了しました".to_owned())?;
        receiver
            .await
            .map_err(|_| "Host接続が終了しました".to_owned())?
            .map_err(|error| error.to_string())
    }
}
