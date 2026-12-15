//! QUIC・WebSocket・TLS・OS・Backend との接続。

pub(crate) mod backend_handler;
pub(crate) mod connection;
pub(crate) mod quic;
pub(crate) mod socket;
pub(crate) mod system;
pub(crate) mod tls;
pub(crate) mod websocket;
