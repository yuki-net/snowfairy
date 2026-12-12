//! ファイル機能と process 機能が扱う純粋なデータ型。

pub use sf_protocol::process::{
    ProcessKind, ProcessOrigin, ProcessRoot, ProcessRootId, ProcessSnapshot, ProcessState,
};
pub use sf_protocol::workspace::{FileEntry, FileEntryKind};
