//! Remote接続の認証・認可と外部resource境界。

mod adapter;
mod model;
mod port;
mod service;
mod wiring;

pub use adapter::backend_handler::BackendRemoteHandler;
pub use adapter::quic::{QUIC_PROTOCOL, QuicServer};
pub use adapter::system::{OsRandom, SystemClock};
pub use adapter::tls::{Tls13ServerConfig, tls13_server_config};
pub use adapter::websocket::WebSocketServer;
pub use model::authorization::{AuthorizationError, SessionGrant};
pub use model::credential::{CredentialId, InvalidCredentialId};
pub use model::limits::{
    AuthenticationTimeout, IdleTimeout, LimitError, MaxConcurrentRequests, MaxFrameSize,
    MaxMessageSize, RemoteLimits, RequestTimeout,
};
pub use model::pairing::PairingToken;
pub use model::rate_limit::{AuthenticationRateLimit, AuthenticationRateLimitError};
pub use port::clock::Clock;
pub use port::handler::{
    RemoteEventReceiver, RemoteRequestHandler, RemoteResponseFuture, RemoteSubscriptionError,
    RemoteSubscriptionFuture,
};
pub use port::random::{RandomError, RandomSource};
pub use service::auth::{
    AccessError, AuthConfig, AuthConfigError, AuthError, AuthPersistence, AuthPersistenceError,
    AuthPolicy, CredentialLifetime, PairingLifetime, RemoteAuth, StoredCredential, StoredDevice,
    WorkspaceResolver,
};
pub use service::session::SharedRemoteAuth;
/// 別 Host へ繋ぐ Client 側の QUIC 接続。Host は Transport 層のここを参照する（#718）。
#[cfg(not(target_arch = "wasm32"))]
pub use sf_client::connection::{
    ClientLimits, ConnectionError, QuicClient, QuicConnection, QuicConnectionConfig,
};
pub use sf_host_runtime::{PathSecurityError, WorkspacePathResolver};
pub use sf_protocol::wire::{
    AcceptedResponse, AuthMethod, AuthProof, AuthRequest, AuthRequired, ClientMessage,
    CredentialHandle, HelloRequest, InvalidSecretHex, IssuedCredential, ServerMessage,
};
pub use wiring::servers::RemoteServers;
