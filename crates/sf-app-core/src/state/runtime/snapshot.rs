//! Client worker が UI へ渡す snapshot。

use sf_protocol::document::DocumentCache;
use sf_protocol::ids::{ConversationId, DocumentId, WorkspaceId};
use sf_protocol::workspace::FileEntry;
use std::path::PathBuf;

use super::client_worker::EditEpoch;
use crate::state::{ConversationRecord, ConversationViewState, DocumentTab};

#[derive(Clone)]
pub struct ClientSnapshot {
    pub sequence: u64,
    pub synchronization_error: Option<String>,
    pub document_owners: std::collections::HashMap<DocumentId, u64>,
    pub tabs: Vec<DocumentTab>,
    pub documents: Vec<DocumentCache>,
    pub active: Option<DocumentId>,
    pub workspace: Option<WorkspaceId>,
    pub root: Option<PathBuf>,
    pub workspace_name: String,
    pub files: Vec<FileEntry>,
    pub conversations: Vec<ConversationRecord>,
    pub projects: Vec<crate::state::Project>,
    pub project_error: Option<String>,
    pub conversation: ConversationId,
    pub view: ConversationViewState,
    pub edit_epoch: EditEpoch,
    pub workspace_view: crate::state::WorkspaceViewState,
}
