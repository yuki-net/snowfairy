//! 一括 close の進捗と失敗。

use sf_protocol::document::DocumentError;
use sf_protocol::editor_core::DocumentId;

/// 一括closeの確認済み進捗。永続化失敗でも閉鎖済みIDを保持する。
#[derive(Debug, Default)]
pub struct DocumentCloseProgress {
    pub closed: Vec<DocumentId>,
}

#[derive(Debug)]
pub struct DocumentCloseFailure {
    pub progress: DocumentCloseProgress,
    pub failed: Option<DocumentId>,
    pub remaining: Vec<DocumentId>,
    pub stage: DocumentCloseStage,
    pub error: DocumentError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentCloseStage {
    Validation,
    Close,
    Persistence,
}

impl std::fmt::Display for DocumentCloseFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let stage = match self.stage {
            DocumentCloseStage::Validation => "確認",
            DocumentCloseStage::Close => "閉鎖",
            DocumentCloseStage::Persistence => "保存",
        };
        let target = self.failed.as_ref().map_or("なし", |id| id.as_str());
        let closed = if self.progress.closed.is_empty() {
            "なし".to_string()
        } else {
            self.progress
                .closed
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        write!(
            f,
            "{stage}段階で失敗しました（対象: {target}、閉鎖済み: {closed}）: {}",
            self.error
        )
    }
}

impl std::error::Error for DocumentCloseFailure {}
