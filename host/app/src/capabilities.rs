//! Hostが提供する操作だけをペアリングで許可する。

/// Hostが提供する操作だけをペアリングで許可する。
pub fn supported_capabilities() -> protocol_wire::CapabilitySet {
    use protocol_wire::{CapabilityId, CapabilitySet, capability::*};
    CapabilitySet::try_new(
        [
            WORKSPACES,
            WORKSPACES_CONNECT,
            WORKSPACES_SWITCH,
            WORKSPACES_REGISTER,
            WORKSPACE_SYNC,
            WORKBENCH_WRITE,
            FILES_READ,
            FILES_WRITE,
            DOCUMENTS_READ,
            DOCUMENTS_WRITE,
            // 拡張イベントの配信可否（redaction）と Git 操作の承認を判断する wire capability。
            protocol_wire::capability::WORKSPACE_GIT_READ,
            protocol_wire::capability::WORKSPACE_GIT_WRITE,
            "workspace.process.read",
            "workspace.process.control",
            "workspace.terminal",
            EXTENSIONS_READ,
            EXTENSIONS_MANAGE,
            EXTENSIONS_EXECUTE,
        ]
        .map(|name| CapabilityId::try_new(name).expect("built-in capability")),
    )
    .expect("bounded capabilities")
}
