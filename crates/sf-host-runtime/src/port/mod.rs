//! Runtime が外へ求める契約。実装は Host の adapter 側が持つ。

mod events;
mod path_probe;
mod workbench;
mod workspace_files;

pub use events::BackendEventSink;
pub use path_probe::PathProbe;
pub use workbench::WorkbenchPersistence;
pub use workspace_files::WorkspaceFileBackend;
