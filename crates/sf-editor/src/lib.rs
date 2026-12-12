//! Editor feature: document session state and the GPUI editor view.
//!
//! `model` は描画に依存しない純粋な型、`state` は文書 Session と会話の保存、
//! `view` は GPUI の表示を持つ。

#[cfg(target_family = "wasm")]
extern crate gpui_preview as gpui;

pub mod model;
pub mod state;
pub mod view;

#[cfg(test)]
pub(crate) use sf_ui_kit::time;
pub(crate) use sf_ui_kit::{components, gpui_compat, timer};
pub(crate) use sf_workspace::actions;
pub(crate) use sf_workspace::ids as id;

pub use state::{ConversationSession, EditorSession};

/// 文書 worker と、UI が共有する snapshot の再エクスポート。
pub mod client_adapter {
    #[cfg(any(test, feature = "testing"))]
    pub use crate::state::client_adapter::fixture;
    pub use crate::state::client_adapter::{DocumentClient, DocumentCloseReport, PersistedView};
    pub use sf_workspace::runtime::client_adapter::{
        ClientSnapshot, ClientWorker, EditChain, EditEpoch, ResponseGate,
    };
}
pub use view::{Editor, EditorEvent, descriptor, rust_descriptor};
