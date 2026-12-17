//! Editor feature: document session state. 画面の Entity は `sf-app-workbench`。
//!
//! `model` は描画に依存しない純粋な型、`state` は文書 Session と会話の保存。

pub mod model;
pub mod state;

pub(crate) use sf_app_core::ids as id;

pub use state::{ConversationSession, EditorSession};

/// 文書 worker と、UI が共有する snapshot の再エクスポート。
pub mod client_adapter {
    #[cfg(any(test, feature = "testing"))]
    pub use crate::state::client_adapter::fixture;
    pub use crate::state::client_adapter::{DocumentClient, DocumentCloseReport, PersistedView};
    pub use sf_app_core::state::runtime::{
        client_worker::{ClientWorker, EditChain, EditEpoch, ResponseGate},
        snapshot::ClientSnapshot,
    };
}
pub use model::{descriptor, rust_descriptor};
