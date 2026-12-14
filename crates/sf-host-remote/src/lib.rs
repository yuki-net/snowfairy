//! Remote接続の認証・認可と外部resource境界。

mod auth;
mod authorization;
mod backend_handler;
mod clock;
mod connection;
mod credential;
#[cfg(test)]
mod git_event_tests;
mod handler;
mod limits;
mod pairing;
mod quic;
mod random;
mod rate_limit;
mod secret;
mod servers;
mod session;
mod socket;
mod tls;
mod websocket;

pub use auth::{
    AccessError, AuthConfig, AuthConfigError, AuthError, AuthPersistence, AuthPersistenceError,
    AuthPolicy, CredentialLifetime, PairingLifetime, RemoteAuth, StoredCredential, StoredDevice,
    WorkspaceResolver,
};
pub use authorization::{AuthorizationError, SessionGrant};
pub use backend_handler::BackendRemoteHandler;
pub use clock::{Clock, SystemClock};
pub use credential::{CredentialId, InvalidCredentialId};
pub use handler::{
    RemoteEventReceiver, RemoteRequestHandler, RemoteResponseFuture, RemoteSubscriptionError,
    RemoteSubscriptionFuture,
};
pub use limits::{
    AuthenticationTimeout, IdleTimeout, LimitError, MaxConcurrentRequests, MaxFrameSize,
    MaxMessageSize, RemoteLimits, RequestTimeout,
};
pub use pairing::PairingToken;
pub use quic::{QUIC_PROTOCOL, QuicServer};
pub use random::{OsRandom, RandomError, RandomSource};
pub use rate_limit::{AuthenticationRateLimit, AuthenticationRateLimitError};
pub use servers::RemoteServers;
pub use session::SharedRemoteAuth;
/// 別 Host へ繋ぐ Client 側の QUIC 接続。Host は Transport 層のここを参照する（#718）。
#[cfg(not(target_arch = "wasm32"))]
pub use sf_app_core::connection::{
    ClientLimits, ConnectionError, QuicClient, QuicConnection, QuicConnectionConfig,
};
pub use sf_host_runtime::{PathSecurityError, WorkspacePathResolver};
pub use sf_protocol::wire::{
    AcceptedResponse, AuthMethod, AuthProof, AuthRequest, AuthRequired, ClientMessage,
    CredentialHandle, HelloRequest, InvalidSecretHex, IssuedCredential, ServerMessage,
};
pub use tls::{Tls13ServerConfig, tls13_server_config};
pub use websocket::WebSocketServer;

pub(crate) fn protocol_error(code: &str) -> ServerMessage {
    let code = sf_protocol::wire::ErrorCode::try_new(code)
        .expect("built-in protocol error code must be valid");
    ServerMessage::Error(sf_protocol::wire::ProtocolError::new(code))
}
