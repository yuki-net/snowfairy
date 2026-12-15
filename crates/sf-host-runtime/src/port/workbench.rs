use sf_protocol::workbench::{ConversationViewState, VersionedViewState};

use crate::WorkbenchStoreResult;

/// 保存処理は状態workerの外で実行する。
pub trait WorkbenchPersistence: Send + Sync {
    fn load(&self) -> std::io::Result<VersionedViewState>;
    fn compare_and_save(
        &self,
        expected: u64,
        view: ConversationViewState,
    ) -> std::io::Result<WorkbenchStoreResult>;
}
