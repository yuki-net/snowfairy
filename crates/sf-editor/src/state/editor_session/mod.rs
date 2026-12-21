use sf_app_core::state::{
    DocumentAction, DocumentCloseDisposition, DocumentCloseFailure, DocumentCloseProgress,
    DocumentCloseStage, DocumentTab, DocumentViewState, WorkspaceDialog, WorkspaceRepository,
    WorkspaceStateRepository, WorkspaceViewState,
};
use sf_protocol::document::{
    Document, DocumentCache, DocumentConnection, DocumentError, Encoding, ExternalChange, Position,
    Revision,
};
use sf_protocol::ids::{DocumentId, WorkspaceId};
use sf_protocol::workspace::{FileEntry, WorkspaceError, WorkspaceIdentity};
use std::{path::Path, path::PathBuf, sync::Arc};

struct OpenDocument {
    id: DocumentId,
    document: Document,
    external_change: ExternalChange,
    view: DocumentViewState,
    can_undo: bool,
    can_redo: bool,
    owner: Option<sf_protocol::ids::SessionId>,
    is_owner: bool,
}

impl OpenDocument {
    fn from_cache(cache: DocumentCache, view: DocumentViewState) -> Self {
        Self {
            id: cache.id,
            document: cache.document,
            external_change: cache.external_change,
            can_undo: cache.can_undo,
            can_redo: cache.can_redo,
            owner: cache.owner,
            is_owner: cache.is_owner,
            view,
        }
    }

    fn update(&mut self, cache: DocumentCache) {
        self.document = cache.document;
        self.external_change = cache.external_change;
        self.can_undo = cache.can_undo;
        self.can_redo = cache.can_redo;
        self.owner = cache.owner;
        self.is_owner = cache.is_owner;
    }
}

/// Host の identity から Workspace の表示名を決める。
///
/// identity を取得できなかった場合は `None` を返す。Remote の root は Host の
/// 実ディレクトリではなく profile の label から作る仮想パスなので、取得失敗時に
/// root から名前を推測すると接続先と無関係な名前を表示してしまう。
fn unix_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn workspace_display_name(
    identity: Result<Option<WorkspaceIdentity>, WorkspaceError>,
    root: &Path,
) -> Option<String> {
    match identity {
        Ok(Some(identity)) => Some(identity.display_name().trim().to_owned()),
        // identity を返さない接続先だけ root のディレクトリ名へ退避する。
        Ok(None) => Some(
            root.file_name()
                .and_then(|name| name.to_str())
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or_default()
                .to_owned(),
        ),
        Err(_) => None,
    }
}

/// UIからDocumentと外部I/Oを分離する、複数文書Workspace編集セッション。
pub struct EditorSession {
    documents: Vec<OpenDocument>,
    active: Option<usize>,
    workspace_root: Option<PathBuf>,
    workspace_restore_root: Option<PathBuf>,
    workspace_id: Option<WorkspaceId>,
    workspace_name: String,
    file_tree: Vec<FileEntry>,
    /// 展開中の directory（Workspace root からの相対パス）。ツリーの状態の所有は
    /// View ではなくこのセッションが持ち、snapshot は表示行だけを配る。
    expanded_directories: std::collections::HashSet<PathBuf>,
    pub(crate) document_connection: Arc<dyn DocumentConnection>,
    pub(crate) repository: Arc<dyn WorkspaceRepository>,
    file_dialog: Arc<dyn WorkspaceDialog>,
    state_repository: Arc<dyn WorkspaceStateRepository>,
    restore_warning: Option<String>,
}

mod close;
mod document;
mod restore;
mod save;
mod session;
mod workspace;
