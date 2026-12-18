use std::path::Path;
use std::sync::Arc;

use sf_protocol::ids::{ConversationId, ProjectId, WorkspaceId};
use sf_protocol::terminal::RestoredTerminal;
use sf_protocol::terminal::TerminalSnapshot;
use sf_protocol::workspace::WorkspaceError;

use crate::state::EditorSession;
use sf_app_core::state::{
    ConversationRecord, ConversationRepository, ConversationState, ConversationViewState, Project,
    SourceRole, WorkspaceViewState, new_conversation_id,
};

#[derive(Clone)]
pub struct ConversationSession {
    pub(super) repository: Arc<dyn ConversationRepository>,
    pub(super) records: Vec<ConversationRecord>,
    pub(super) active: ConversationId,
    pub(super) next_id: u64,
    pub(super) projects: Vec<Project>,
    pub(super) load_error: Option<String>,
    pub(super) persisted: ConversationState,
}

mod bound_capture;
mod session_state;
mod session_switching;
