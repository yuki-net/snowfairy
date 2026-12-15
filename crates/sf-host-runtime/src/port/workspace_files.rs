use std::path::Path;

use sf_protocol::document::{DocumentError, DocumentRepository};

use crate::{FileMetadata, PathProbe, WorkspaceEntry};

/// Workspace内のDocument I/Oと直下一覧だけをbackend stateへ公開するport。
pub trait WorkspaceFileBackend: DocumentRepository + PathProbe {
    fn create_directory(&self, directory: &Path) -> Result<(), DocumentError>;
    fn list_children(&self, directory: &Path) -> Result<Vec<WorkspaceEntry>, DocumentError>;

    /// 外部変更の判定に使うメタデータ。未対応の backend は fingerprint を使う。
    fn metadata(&self, path: &Path) -> Result<Option<FileMetadata>, DocumentError> {
        Ok(self.fingerprint(path)?.map(|fingerprint| FileMetadata {
            byte_len: fingerprint.byte_len,
            modified_nanos: fingerprint.modified_nanos,
        }))
    }

    /// Workspace 配下のファイル変更通知。未対応の backend は `None`。
    fn changes(&self) -> Option<std::sync::mpsc::Receiver<()>> {
        None
    }
}
