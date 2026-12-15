//! OS・ファイルシステム・プロセスに触れる実装。

mod credentials;
mod host_name;
mod identity;
mod loopback;
pub mod process;
mod search;
mod workbench_store;
mod workspace_repository;
mod workspace_store;

pub use credentials::{CredentialStore, CredentialStoreError};
pub use host_name::host_name;
pub use identity::{Error, HostIdentity, protect};
pub use loopback::{ConnectionGate, LoopbackBackend};
pub use search::LocalWorkspaceSearchBackend;
pub use workbench_store::LocalWorkbenchStore;
pub use workspace_repository::LocalWorkspaceRepository;
pub use workspace_store::{WorkspaceRecord, WorkspaceStore, WorkspaceStoreError};
