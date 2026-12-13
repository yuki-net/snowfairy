use serde::{Deserialize, Serialize};

use crate::wire::{
    DocumentCloseResponse, DocumentCreateResponse, DocumentEditResponse, DocumentHistoryResponse,
    DocumentOpenResponse, DocumentSaveResponse, FileTreeResponse, ProtocolError, SnapshotResponse,
    WorkspaceCloseResponse, WorkspaceConnectResponse, WorkspaceListResponse,
    WorkspaceSearchResponse,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
/// Host から Client への応答。tag は method 名。
pub enum ResponseBody {
    #[serde(rename = "workbench.get")]
    WorkbenchGet(crate::wire::WorkbenchSnapshot),
    #[serde(rename = "workbench.put")]
    WorkbenchPut(crate::wire::WorkbenchPutResponse),
    #[serde(rename = "host.worktree_path")]
    HostWorktree(String),
    #[serde(rename = "host.register_workspace")]
    HostRegister(crate::wire::WorkspaceSummary),
    #[serde(rename = "host.invite")]
    HostInvite(crate::wire::HostInviteResponse),
    #[serde(rename = "host.addresses.list")]
    HostAddressList(crate::wire::HostAddressListResponse),
    #[serde(rename = "host.devices.list")]
    HostDeviceList(crate::wire::HostDeviceListResponse),
    #[serde(rename = "host.devices.revoke")]
    HostDeviceRevoke(crate::wire::HostDeviceRevokeResponse),
    #[serde(rename = "host.extensions.list")]
    HostExtensions(crate::wire::HostExtensionsListResponse),
    #[serde(rename = "host.extensions.set_enabled")]
    HostExtensionSetEnabled(crate::wire::HostExtensionSetEnabledResponse),
    #[serde(rename = "host.extensions.capabilities")]
    HostExtensionCapabilities(crate::wire::HostExtensionCapabilitiesResponse),
    #[serde(rename = "host.extensions.set_capability")]
    HostExtensionSetCapability(crate::wire::HostExtensionSetCapabilityResponse),
    #[serde(rename = "host.extensions.dispatch")]
    HostExtensionDispatch(crate::wire::HostExtensionDispatchResponse),
    #[serde(rename = "host.v2panels.list")]
    HostV2PanelsList(crate::wire::HostV2PanelsListResponse),
    #[serde(rename = "host.v2panels.action")]
    HostV2PanelsAction(crate::wire::HostV2PanelsActionResponse),
    #[serde(rename = "host.extensions.event")]
    HostExtensionEvent(crate::wire::HostExtensionEventResponse),
    #[serde(rename = "terminal")]
    Terminal(crate::wire::TerminalResponse),
    #[serde(rename = "document.relocate")]
    DocumentRelocate(crate::wire::DocumentCloseResponse),
    #[serde(rename = "files.create_directory")]
    CreateDirectory(crate::wire::CreateDirectoryResponse),
    #[serde(rename = "document.inspect")]
    DocumentInspect(DocumentHistoryResponse),
    #[serde(rename = "document.untitled")]
    DocumentUntitled(DocumentHistoryResponse),
    #[serde(rename = "document.save_as")]
    DocumentSaveAs(DocumentHistoryResponse),
    #[serde(rename = "document.reload")]
    DocumentReload(DocumentHistoryResponse),
    #[serde(rename = "document.discard")]
    DocumentDiscard(crate::wire::DocumentDiscardResponse),
    #[serde(rename = "workspace.execute")]
    WorkspaceExecute(crate::wire::WorkspaceOperationResponse),
    #[serde(rename = "workspace.list")]
    WorkspaceList(WorkspaceListResponse),
    #[serde(rename = "workspace.connect")]
    WorkspaceConnect(WorkspaceConnectResponse),
    #[serde(rename = "workspace.close")]
    WorkspaceClose(WorkspaceCloseResponse),
    #[serde(rename = "workspace.view.subscribe")]
    WorkspaceViewSubscribe(crate::wire::WorkspaceViewSnapshot),
    #[serde(rename = "workspace.view.unsubscribe")]
    WorkspaceViewUnsubscribe(crate::wire::WorkspaceViewUnsubscribeResponse),
    #[serde(rename = "workspace.view.update")]
    WorkspaceViewUpdate(crate::wire::WorkspaceViewUpdateResponse),
    #[serde(rename = "files.tree")]
    FileTree(FileTreeResponse),
    #[serde(rename = "workspace.search")]
    WorkspaceSearch(WorkspaceSearchResponse),
    #[serde(rename = "document.open")]
    DocumentOpen(DocumentOpenResponse),
    #[serde(rename = "document.create")]
    DocumentCreate(DocumentCreateResponse),
    #[serde(rename = "document.edit")]
    DocumentEdit(DocumentEditResponse),
    #[serde(rename = "document.save")]
    DocumentSave(DocumentSaveResponse),
    #[serde(rename = "document.undo")]
    DocumentUndo(DocumentHistoryResponse),
    #[serde(rename = "document.redo")]
    DocumentRedo(DocumentHistoryResponse),
    #[serde(rename = "document.close")]
    DocumentClose(DocumentCloseResponse),
    #[serde(rename = "document.claim")]
    DocumentClaim(crate::wire::DocumentCommandResponse),
    #[serde(rename = "document.release")]
    DocumentRelease(crate::wire::DocumentCommandResponse),
    #[serde(rename = "workspace.targets.list")]
    WorkspaceTargets(crate::wire::WorkspaceTargetsResponse),
    #[serde(rename = "workspace.targets.select")]
    WorkspaceTargetsSelect(crate::wire::WorkspaceTargetsResponse),
    #[serde(rename = "workspace.targets.create")]
    WorkspaceTargetsCreate(crate::wire::WorkspaceTargetsCreateResponse),
    #[serde(rename = "workspace.targets.destroy")]
    WorkspaceTargetsDestroy(crate::wire::WorkspaceTargetsDestroyResponse),
    #[serde(rename = "workspace.targets.fs.read")]
    WorkspaceTargetsFsRead(crate::wire::WorkspaceTargetsFsReadResponse),
    #[serde(rename = "workspace.targets.fs.write")]
    WorkspaceTargetsFsWrite(crate::wire::WorkspaceTargetsFsWriteResponse),
    #[serde(rename = "workspace.targets.ports")]
    WorkspaceTargetsPorts(crate::wire::WorkspaceTargetsPortsResponse),
    #[serde(rename = "workspace.targets.exec.start")]
    WorkspaceTargetsExecStart(crate::wire::WorkspaceTargetsExecStartResponse),
    #[serde(rename = "workspace.targets.exec.poll")]
    WorkspaceTargetsExecPoll(crate::wire::WorkspaceTargetsExecPollResponse),
    #[serde(rename = "workspace.targets.exec.cancel")]
    WorkspaceTargetsExecCancel(crate::wire::WorkspaceTargetsExecCancelResponse),
    #[serde(rename = "snapshot.resync")]
    SnapshotResync(SnapshotResponse),
    #[serde(rename = "error")]
    Error(ProtocolError),
}

impl ResponseBody {
    pub const fn method(&self) -> Option<&'static str> {
        match self {
            Self::WorkbenchGet(_) => Some("workbench.get"),
            Self::WorkbenchPut(_) => Some("workbench.put"),
            Self::HostWorktree(_) => Some("host.worktree_path"),
            Self::HostRegister(_) => Some("host.register_workspace"),
            Self::HostInvite(_) => Some("host.invite"),
            Self::HostAddressList(_) => Some("host.addresses.list"),
            Self::HostDeviceList(_) => Some("host.devices.list"),
            Self::HostDeviceRevoke(_) => Some("host.devices.revoke"),
            Self::HostExtensions(_) => Some("host.extensions.list"),
            Self::HostExtensionSetEnabled(_) => Some("host.extensions.set_enabled"),
            Self::HostExtensionCapabilities(_) => Some("host.extensions.capabilities"),
            Self::HostExtensionSetCapability(_) => Some("host.extensions.set_capability"),
            Self::HostExtensionDispatch(_) => Some("host.extensions.dispatch"),
            Self::HostV2PanelsList(_) => Some("host.v2panels.list"),
            Self::HostV2PanelsAction(_) => Some("host.v2panels.action"),
            Self::HostExtensionEvent(_) => Some("host.extensions.event"),
            Self::Terminal(_) => Some("terminal"),
            Self::DocumentRelocate(_) => Some("document.relocate"),
            Self::CreateDirectory(_) => Some("files.create_directory"),
            Self::DocumentInspect(_) => Some("document.inspect"),
            Self::DocumentUntitled(_) => Some("document.untitled"),
            Self::DocumentSaveAs(_) => Some("document.save_as"),
            Self::DocumentReload(_) => Some("document.reload"),
            Self::DocumentDiscard(_) => Some("document.discard"),
            Self::WorkspaceExecute(_) => Some("workspace.execute"),
            Self::WorkspaceList(_) => Some("workspace.list"),
            Self::WorkspaceConnect(_) => Some("workspace.connect"),
            Self::WorkspaceClose(_) => Some("workspace.close"),
            Self::WorkspaceViewSubscribe(_) => Some("workspace.view.subscribe"),
            Self::WorkspaceViewUnsubscribe(_) => Some("workspace.view.unsubscribe"),
            Self::WorkspaceViewUpdate(_) => Some("workspace.view.update"),
            Self::FileTree(_) => Some("files.tree"),
            Self::WorkspaceSearch(_) => Some("workspace.search"),
            Self::DocumentOpen(_) => Some("document.open"),
            Self::DocumentCreate(_) => Some("document.create"),
            Self::DocumentEdit(_) => Some("document.edit"),
            Self::DocumentSave(_) => Some("document.save"),
            Self::DocumentUndo(_) => Some("document.undo"),
            Self::DocumentRedo(_) => Some("document.redo"),
            Self::DocumentClose(_) => Some("document.close"),
            Self::DocumentClaim(_) => Some("document.claim"),
            Self::DocumentRelease(_) => Some("document.release"),
            Self::WorkspaceTargets(_) => Some("workspace.targets.list"),
            Self::WorkspaceTargetsSelect(_) => Some("workspace.targets.select"),
            Self::WorkspaceTargetsCreate(_) => Some("workspace.targets.create"),
            Self::WorkspaceTargetsDestroy(_) => Some("workspace.targets.destroy"),
            Self::WorkspaceTargetsFsRead(_) => Some("workspace.targets.fs.read"),
            Self::WorkspaceTargetsFsWrite(_) => Some("workspace.targets.fs.write"),
            Self::WorkspaceTargetsPorts(_) => Some("workspace.targets.ports"),
            Self::WorkspaceTargetsExecStart(_) => Some("workspace.targets.exec.start"),
            Self::WorkspaceTargetsExecPoll(_) => Some("workspace.targets.exec.poll"),
            Self::WorkspaceTargetsExecCancel(_) => Some("workspace.targets.exec.cancel"),
            Self::SnapshotResync(_) => Some("snapshot.resync"),
            Self::Error(_) => None,
        }
    }
}
