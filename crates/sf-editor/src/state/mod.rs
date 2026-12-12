//! 文書 Session と会話の保存状態。

pub mod client_adapter;
mod conversation;
mod editor_session;

#[cfg(test)]
mod tests;

pub use conversation::ConversationSession;
pub use editor_session::EditorSession;
pub use sf_workspace::client_state::{
    DocumentCloseFailure, DocumentCloseProgress, DocumentCloseStage,
};
