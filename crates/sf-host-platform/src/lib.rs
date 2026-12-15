mod adapter;

pub use adapter::process;
pub use adapter::{
    ConnectionGate, CredentialStore, CredentialStoreError, Error, HostIdentity,
    LocalWorkbenchStore, LocalWorkspaceRepository, LocalWorkspaceSearchBackend, LoopbackBackend,
    WorkspaceRecord, WorkspaceStore, WorkspaceStoreError, host_name, protect,
};
