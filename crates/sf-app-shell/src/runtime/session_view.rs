//! Workspace の view state 共有のハンドル。
//!
//! platform の差（Desktop の購読 session / Web の接続側 watch）は `sf-app-shell` の
//! `SessionViewHandle` が内側に吸収しているため、この re-export は cfg を持たない。
pub use sf_app_core::client_state::SessionViewHandle;
