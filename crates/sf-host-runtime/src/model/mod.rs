//! Runtime が所有する値・検証・エラー。
//!
//! 正規状態と同じ Runtime の寿命で扱うため、独立 crate にはしない。

pub(crate) mod auth;
pub(crate) mod document;
pub(crate) mod error;
pub(crate) mod events;
pub(crate) mod workbench;
pub(crate) mod workspace;

pub(crate) use document::{DocumentRegistry, DocumentResource};
pub(crate) use workbench as workbench_state;
