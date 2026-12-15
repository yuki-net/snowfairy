//! Desktop と Remote client が共有する Workspace・Document の正規状態。
//!
//! 状態・操作判断・値は同じ Runtime の寿命で扱うため、1 crate のモジュールとして持つ。

mod model;
mod port;
mod service;

pub use model::auth::{DeviceStatus, StoredCredential, StoredDevice};
pub use model::error::BackendStateError;
pub use model::events::BackendEventReceiver;
pub use model::workbench::{WorkbenchStateError, WorkbenchStoreResult};
pub use model::workspace::{FileMetadata, PathSecurityError, WorkspaceEntry, WorkspaceEntryKind};
pub use port::{BackendEventSink, PathProbe, WorkbenchPersistence, WorkspaceFileBackend};
pub use service::client::EmbeddedClient;
pub use service::path_resolver::WorkspacePathResolver;
pub use service::resource_guard::ResourceGuard;
pub use service::state::{BackendSession, BackendState, WorkspaceRegistration};
pub use service::{BackendService, BackendServiceError};
