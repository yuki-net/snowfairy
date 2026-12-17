//! ファイル機能と process 機能が扱う純粋なデータ型。

mod descriptor;

pub use descriptor::{RESOURCES_PANEL_ID, files_descriptor, resource_descriptor};

pub use sf_protocol::process::{
    ProcessKind, ProcessOrigin, ProcessRoot, ProcessRootId, ProcessSnapshot, ProcessState,
};
pub use sf_protocol::workspace::{FileEntry, FileEntryKind};
