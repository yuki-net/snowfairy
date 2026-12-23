//! Client worker が UI へ渡す snapshot。

use sf_protocol::document::DocumentCache;
use sf_protocol::ids::{ConversationId, DocumentId, WorkspaceId};
use sf_protocol::workspace::FileEntry;
use std::path::PathBuf;

use super::client_worker::EditEpoch;
use crate::state::{ConversationRecord, ConversationViewState, DocumentTab};

/// ファイルツリーの表示行。snapshot はツリー全体ではなく表示行だけを配る。
/// `expanded` はディレクトリ行の開閉表示に使い、状態の所有は core が持つ。
#[derive(Clone)]
pub struct FileRow {
    pub entry: FileEntry,
    pub expanded: bool,
}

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
    pub files: Vec<FileRow>,
    pub conversations: Vec<ConversationRecord>,
    pub projects: Vec<crate::state::Project>,
    pub project_error: Option<String>,
    pub conversation: ConversationId,
    pub view: ConversationViewState,
    pub edit_epoch: EditEpoch,
    pub workspace_view: crate::state::WorkspaceViewState,
}
