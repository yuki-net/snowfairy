use serde::{Deserialize, Serialize};

use crate::{
    DocumentCloseRequest, DocumentCreateRequest, DocumentEditRequest, DocumentHistoryRequest,
    DocumentOpenRequest, DocumentSaveRequest, FileTreeRequest, SnapshotRequest,
    WorkspaceCloseRequest, WorkspaceConnectRequest, WorkspaceId, WorkspaceListRequest,
    WorkspaceSearchRequest, capability,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
/// Client から Host への要求。tag は method 名。
pub enum RequestBody {
    #[serde(rename = "workbench.get")]
    WorkbenchGet(crate::WorkbenchGetRequest),
    #[serde(rename = "workbench.put")]
    WorkbenchPut(crate::WorkbenchPutRequest),
    #[serde(rename = "host.worktree_path")]
    HostWorktree(protocol_types::editor_core::TaskId),
    #[serde(rename = "host.register_workspace")]
    HostRegister(crate::HostRegisterRequest),
    #[serde(rename = "host.invite")]
    HostInvite(crate::HostInviteRequest),
    #[serde(rename = "host.addresses.list")]
    HostAddressList(crate::HostAddressListRequest),
    #[serde(rename = "host.devices.list")]
    HostDeviceList(crate::HostDeviceListRequest),
    #[serde(rename = "host.devices.revoke")]
    HostDeviceRevoke(crate::HostDeviceRevokeRequest),
    #[serde(rename = "host.extensions.list")]
    HostExtensions(crate::HostExtensionsListRequest),
    #[serde(rename = "host.extensions.set_enabled")]
    HostExtensionSetEnabled(crate::HostExtensionSetEnabledRequest),
    #[serde(rename = "host.extensions.capabilities")]
    HostExtensionCapabilities(crate::HostExtensionCapabilitiesRequest),
    #[serde(rename = "host.extensions.set_capability")]
    HostExtensionSetCapability(crate::HostExtensionSetCapabilityRequest),
    #[serde(rename = "host.extensions.dispatch")]
    HostExtensionDispatch(crate::HostExtensionDispatchRequest),
    #[serde(rename = "host.v2panels.list")]
    HostV2PanelsList(crate::HostV2PanelsListRequest),
    #[serde(rename = "host.v2panels.action")]
    HostV2PanelsAction(crate::HostV2PanelsActionRequest),
    #[serde(rename = "host.extensions.event")]
    HostExtensionEvent(crate::HostExtensionEventRequest),
    #[serde(rename = "terminal")]
    Terminal(crate::TerminalRequest),
    #[serde(rename = "document.relocate")]
    DocumentRelocate(crate::DocumentRelocateRequest),
    #[serde(rename = "files.create_directory")]
    CreateDirectory(crate::CreateDirectoryRequest),
    #[serde(rename = "document.inspect")]
    DocumentInspect(crate::DocumentInspectRequest),
    #[serde(rename = "document.untitled")]
    DocumentUntitled(crate::DocumentUntitledRequest),
    #[serde(rename = "document.save_as")]
    DocumentSaveAs(crate::DocumentSaveAsRequest),
    #[serde(rename = "document.reload")]
    DocumentReload(DocumentHistoryRequest),
    #[serde(rename = "document.discard")]
    DocumentDiscard(crate::DocumentDiscardRequest),
    #[serde(rename = "workspace.execute")]
    WorkspaceExecute(crate::WorkspaceOperationRequest),
    #[serde(rename = "workspace.list")]
    WorkspaceList(WorkspaceListRequest),
    #[serde(rename = "workspace.connect")]
    WorkspaceConnect(WorkspaceConnectRequest),
    #[serde(rename = "workspace.close")]
    WorkspaceClose(WorkspaceCloseRequest),
    #[serde(rename = "workspace.view.subscribe")]
    WorkspaceViewSubscribe(crate::WorkspaceViewSubscribeRequest),
    #[serde(rename = "workspace.view.unsubscribe")]
    WorkspaceViewUnsubscribe(crate::WorkspaceViewUnsubscribeRequest),
    #[serde(rename = "workspace.view.update")]
    WorkspaceViewUpdate(crate::WorkspaceViewUpdateRequest),
    #[serde(rename = "files.tree")]
    FileTree(FileTreeRequest),
    #[serde(rename = "workspace.search")]
    WorkspaceSearch(WorkspaceSearchRequest),
    #[serde(rename = "document.open")]
    DocumentOpen(DocumentOpenRequest),
    #[serde(rename = "document.create")]
    DocumentCreate(DocumentCreateRequest),
    #[serde(rename = "document.edit")]
    DocumentEdit(DocumentEditRequest),
    #[serde(rename = "document.save")]
    DocumentSave(DocumentSaveRequest),
    #[serde(rename = "document.undo")]
    DocumentUndo(DocumentHistoryRequest),
    #[serde(rename = "document.redo")]
    DocumentRedo(DocumentHistoryRequest),
    #[serde(rename = "document.close")]
    DocumentClose(DocumentCloseRequest),
    #[serde(rename = "document.claim")]
    DocumentClaim(crate::DocumentClaimRequest),
    #[serde(rename = "document.release")]
    DocumentRelease(crate::DocumentReleaseRequest),
    #[serde(rename = "workspace.targets.list")]
    WorkspaceTargets(crate::WorkspaceTargetsListRequest),
    #[serde(rename = "workspace.targets.select")]
    WorkspaceTargetsSelect(crate::WorkspaceTargetsSelectRequest),
    #[serde(rename = "workspace.targets.create")]
    WorkspaceTargetsCreate(crate::WorkspaceTargetsCreateRequest),
    #[serde(rename = "workspace.targets.destroy")]
    WorkspaceTargetsDestroy(crate::WorkspaceTargetsDestroyRequest),
    #[serde(rename = "workspace.targets.fs.read")]
    WorkspaceTargetsFsRead(crate::WorkspaceTargetsFsReadRequest),
    #[serde(rename = "workspace.targets.fs.write")]
    WorkspaceTargetsFsWrite(crate::WorkspaceTargetsFsWriteRequest),
    #[serde(rename = "workspace.targets.ports")]
    WorkspaceTargetsPorts(crate::WorkspaceTargetsPortsRequest),
    #[serde(rename = "workspace.targets.exec.start")]
    WorkspaceTargetsExecStart(crate::WorkspaceTargetsExecStartRequest),
    #[serde(rename = "workspace.targets.exec.poll")]
    WorkspaceTargetsExecPoll(crate::WorkspaceTargetsExecPollRequest),
    #[serde(rename = "workspace.targets.exec.cancel")]
    WorkspaceTargetsExecCancel(crate::WorkspaceTargetsExecCancelRequest),
    #[serde(rename = "snapshot.resync")]
    SnapshotResync(SnapshotRequest),
}

impl RequestBody {
    pub const fn method(&self) -> &'static str {
        match self {
            Self::WorkbenchGet(_) => "workbench.get",
            Self::WorkbenchPut(_) => "workbench.put",
            Self::HostWorktree(_) => "host.worktree_path",
            Self::HostRegister(_) => "host.register_workspace",
            Self::HostInvite(_) => "host.invite",
            Self::HostAddressList(_) => "host.addresses.list",
            Self::HostDeviceList(_) => "host.devices.list",
            Self::HostDeviceRevoke(_) => "host.devices.revoke",
            Self::HostExtensions(_) => "host.extensions.list",
            Self::HostExtensionSetEnabled(_) => "host.extensions.set_enabled",
            Self::HostExtensionCapabilities(_) => "host.extensions.capabilities",
            Self::HostExtensionSetCapability(_) => "host.extensions.set_capability",
            Self::HostExtensionDispatch(_) => "host.extensions.dispatch",
            Self::HostV2PanelsList(_) => "host.v2panels.list",
            Self::HostV2PanelsAction(_) => "host.v2panels.action",
            Self::HostExtensionEvent(_) => "host.extensions.event",
            Self::Terminal(_) => "terminal",
            Self::DocumentRelocate(_) => "document.relocate",
            Self::CreateDirectory(_) => "files.create_directory",
            Self::DocumentInspect(_) => "document.inspect",
            Self::DocumentUntitled(_) => "document.untitled",
            Self::DocumentSaveAs(_) => "document.save_as",
            Self::DocumentReload(_) => "document.reload",
            Self::DocumentDiscard(_) => "document.discard",
            Self::WorkspaceExecute(_) => "workspace.execute",
            Self::WorkspaceList(_) => "workspace.list",
            Self::WorkspaceConnect(_) => "workspace.connect",
            Self::WorkspaceClose(_) => "workspace.close",
            Self::WorkspaceViewSubscribe(_) => "workspace.view.subscribe",
            Self::WorkspaceViewUnsubscribe(_) => "workspace.view.unsubscribe",
            Self::WorkspaceViewUpdate(_) => "workspace.view.update",
            Self::FileTree(_) => "files.tree",
            Self::WorkspaceSearch(_) => "workspace.search",
            Self::DocumentOpen(_) => "document.open",
            Self::DocumentCreate(_) => "document.create",
            Self::DocumentEdit(_) => "document.edit",
            Self::DocumentSave(_) => "document.save",
            Self::DocumentUndo(_) => "document.undo",
            Self::DocumentRedo(_) => "document.redo",
            Self::DocumentClose(_) => "document.close",
            Self::DocumentClaim(_) => "document.claim",
            Self::DocumentRelease(_) => "document.release",
            Self::WorkspaceTargets(_) => "workspace.targets.list",
            Self::WorkspaceTargetsSelect(_) => "workspace.targets.select",
            Self::WorkspaceTargetsCreate(_) => "workspace.targets.create",
            Self::WorkspaceTargetsDestroy(_) => "workspace.targets.destroy",
            Self::WorkspaceTargetsFsRead(_) => "workspace.targets.fs.read",
            Self::WorkspaceTargetsFsWrite(_) => "workspace.targets.fs.write",
            Self::WorkspaceTargetsPorts(_) => "workspace.targets.ports",
            Self::WorkspaceTargetsExecStart(_) => "workspace.targets.exec.start",
            Self::WorkspaceTargetsExecPoll(_) => "workspace.targets.exec.poll",
            Self::WorkspaceTargetsExecCancel(_) => "workspace.targets.exec.cancel",
            Self::SnapshotResync(_) => "snapshot.resync",
        }
    }

    /// 要求に必要な capability。`None` は接続済みの Session なら誰でも要求できる。
    pub const fn required_capability(&self) -> Option<&'static str> {
        match self {
            Self::WorkbenchGet(_) => Some(capability::WORKSPACE_SYNC),
            Self::WorkbenchPut(_) => Some(capability::WORKBENCH_WRITE),
            Self::HostRegister(_) => Some(capability::WORKSPACES_REGISTER),
            // 招待は Workspace を切り替えられる Session に限る。Workspace に閉じた
            // ゲストが切り替え可能な招待を発行できると、自分の範囲外へ権限を広げられる。
            Self::HostInvite(_) => Some(capability::WORKSPACES_SWITCH),
            // 接続先の候補は、接続済みの Session なら誰でも要求できる。
            Self::HostAddressList(_) => None,
            Self::HostWorktree(_) | Self::DocumentRelocate(_) => Some(capability::HOST_MANAGE),
            Self::HostDeviceList(_) | Self::HostDeviceRevoke(_) => Some(capability::HOST_MANAGE),
            Self::HostExtensionDispatch(_) | Self::HostExtensionEvent(_) => {
                Some(capability::EXTENSIONS_EXECUTE)
            }
            Self::HostV2PanelsList(_) => Some(capability::EXTENSIONS_READ),
            Self::HostV2PanelsAction(_) => Some(capability::EXTENSIONS_EXECUTE),
            Self::Terminal(_) => Some(capability::WORKSPACE_TERMINAL),
            Self::HostExtensionSetEnabled(_) | Self::HostExtensionSetCapability(_) => {
                Some(capability::EXTENSIONS_MANAGE)
            }
            Self::HostExtensions(_) | Self::HostExtensionCapabilities(_) => {
                Some(capability::EXTENSIONS_READ)
            }
            Self::CreateDirectory(_) => Some(capability::FILES_WRITE),
            Self::DocumentInspect(_) => Some(capability::DOCUMENTS_READ),
            Self::DocumentUntitled(_)
            | Self::DocumentSaveAs(_)
            | Self::DocumentReload(_)
            | Self::DocumentDiscard(_) => Some(capability::DOCUMENTS_WRITE),
            Self::WorkspaceExecute(request) => Some(request.operation.required_capability()),
            Self::WorkspaceList(_) => Some(capability::WORKSPACES),
            Self::WorkspaceConnect(_) | Self::WorkspaceClose(_) => {
                Some(capability::WORKSPACES_CONNECT)
            }
            Self::WorkspaceViewSubscribe(_) | Self::WorkspaceViewUnsubscribe(_) => {
                Some(capability::WORKSPACE_SYNC)
            }
            Self::WorkspaceViewUpdate(_) => Some(capability::WORKBENCH_WRITE),
            Self::FileTree(_) | Self::WorkspaceSearch(_) => Some(capability::FILES_READ),
            Self::DocumentOpen(_) | Self::DocumentClose(_) => Some(capability::DOCUMENTS_READ),
            Self::DocumentCreate(_)
            | Self::DocumentEdit(_)
            | Self::DocumentSave(_)
            | Self::DocumentUndo(_)
            | Self::DocumentRedo(_)
            | Self::DocumentClaim(_)
            | Self::DocumentRelease(_) => Some(capability::DOCUMENTS_WRITE),
            // 実行ターゲットの一覧は Workspace の状態の読み取りとして扱う。
            Self::WorkspaceTargets(_) | Self::WorkspaceTargetsPorts(_) => {
                Some(capability::WORKSPACE_SYNC)
            }
            // 選択は Workspace ごとの状態を書き換える操作として扱う。
            Self::WorkspaceTargetsSelect(_)
            | Self::WorkspaceTargetsCreate(_)
            | Self::WorkspaceTargetsDestroy(_) => Some(capability::WORKBENCH_WRITE),
            // ファイル操作は既存の files 権限に従う。
            Self::WorkspaceTargetsFsRead(_) => Some(capability::FILES_READ),
            Self::WorkspaceTargetsFsWrite(_) => Some(capability::FILES_WRITE),
            // コマンド実行は端末と同じ実行権限を要求する。
            Self::WorkspaceTargetsExecStart(_)
            | Self::WorkspaceTargetsExecPoll(_)
            | Self::WorkspaceTargetsExecCancel(_) => Some(capability::WORKSPACE_TERMINAL),
            Self::SnapshotResync(_) => Some(capability::WORKSPACE_SYNC),
        }
    }

    /// Request自身が明示するWorkspace。Resource ID経由のRequestはbackend所有権表で解決する。
    pub const fn workspace_id(&self) -> Option<&WorkspaceId> {
        match self {
            Self::WorkbenchGet(request) => Some(&request.workspace_id),
            Self::WorkbenchPut(request) => Some(&request.workspace_id),
            Self::HostRegister(_)
            | Self::HostWorktree(_)
            | Self::HostInvite(_)
            | Self::HostAddressList(_)
            | Self::HostDeviceList(_)
            | Self::HostDeviceRevoke(_)
            | Self::HostExtensions(_)
            | Self::HostExtensionSetEnabled(_)
            | Self::HostExtensionCapabilities(_)
            | Self::HostExtensionSetCapability(_)
            | Self::HostExtensionDispatch(_)
            | Self::HostV2PanelsList(_)
            | Self::HostV2PanelsAction(_)
            | Self::DocumentRelocate(_) => None,
            Self::HostExtensionEvent(request) => Some(&request.workspace_id),
            Self::Terminal(request) => Some(request.workspace_id()),
            Self::CreateDirectory(request) => Some(&request.workspace_id),
            Self::DocumentUntitled(request) => Some(&request.workspace_id),
            Self::DocumentInspect(_)
            | Self::DocumentSaveAs(_)
            | Self::DocumentReload(_)
            | Self::DocumentDiscard(_) => None,
            Self::WorkspaceExecute(request) => Some(&request.workspace_id),
            Self::WorkspaceList(_) => None,
            Self::WorkspaceConnect(request) => Some(&request.workspace_id),
            Self::WorkspaceClose(request) => Some(&request.workspace_id),
            Self::WorkspaceViewSubscribe(request) => Some(&request.workspace_id),
            Self::WorkspaceViewUnsubscribe(request) => Some(&request.workspace_id),
            Self::WorkspaceViewUpdate(request) => Some(&request.workspace_id),
            Self::FileTree(request) => Some(&request.workspace_id),
            Self::WorkspaceSearch(request) => Some(&request.workspace_id),
            Self::DocumentOpen(request) => Some(&request.workspace_id),
            Self::DocumentCreate(request) => Some(&request.workspace_id),
            Self::WorkspaceTargets(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsSelect(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsCreate(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsDestroy(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsFsRead(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsFsWrite(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsPorts(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsExecStart(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsExecPoll(request) => Some(&request.workspace_id),
            Self::WorkspaceTargetsExecCancel(request) => Some(&request.workspace_id),
            Self::SnapshotResync(request) => Some(&request.workspace_id),
            Self::DocumentEdit(_)
            | Self::DocumentSave(_)
            | Self::DocumentUndo(_)
            | Self::DocumentRedo(_)
            | Self::DocumentClose(_)
            | Self::DocumentClaim(_)
            | Self::DocumentRelease(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorkspaceId;

    #[test]
    fn workbench_write_requires_its_own_capability_and_workspace() {
        let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
        let read = RequestBody::WorkbenchGet(crate::WorkbenchGetRequest {
            workspace_id: workspace_id.clone(),
        });
        let write = RequestBody::WorkbenchPut(crate::WorkbenchPutRequest {
            workspace_id: workspace_id.clone(),
            expected_revision: 0,
            view: serde_json::json!({}),
        });
        assert_eq!(read.required_capability(), Some(capability::WORKSPACE_SYNC));
        assert_eq!(
            write.required_capability(),
            Some(capability::WORKBENCH_WRITE)
        );
        assert_eq!(write.workspace_id(), Some(&workspace_id));
    }

    #[test]
    fn document_discard_is_revision_checked_write_operation() {
        let request = RequestBody::DocumentDiscard(crate::DocumentDiscardRequest {
            document_id: crate::DocumentId::try_new("document-1").unwrap(),
            base_revision: crate::Revision::new(12),
        });
        assert_eq!(request.method(), "document.discard");
        assert_eq!(
            request.required_capability(),
            Some(capability::DOCUMENTS_WRITE)
        );
        assert_eq!(request.workspace_id(), None);
        let encoded = serde_json::to_string(&request).unwrap();
        assert_eq!(
            serde_json::from_str::<RequestBody>(&encoded).unwrap(),
            request
        );
        assert!(encoded.contains("\"base_revision\":12"));
    }

    #[test]
    fn legacy_terminal_request_is_rejected() {
        let value = serde_json::json!({"type": "terminal.start", "payload": {}});
        assert!(serde_json::from_value::<RequestBody>(value).is_err());
    }

    #[test]
    fn terminal_requests_are_scoped_to_their_workspace_and_capability() {
        let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
        let request = RequestBody::Terminal(crate::TerminalRequest::List {
            workspace_id: workspace_id.clone(),
            cwd: Some(crate::WorkspaceRelativePath::parse("crates/app").unwrap()),
        });
        assert_eq!(request.method(), "terminal");
        assert_eq!(
            request.required_capability(),
            Some(capability::WORKSPACE_TERMINAL)
        );
        assert_eq!(request.workspace_id(), Some(&workspace_id));
        let encoded = serde_json::to_string(&request).unwrap();
        assert_eq!(
            serde_json::from_str::<RequestBody>(&encoded).unwrap(),
            request
        );
    }

    #[test]
    fn view_state_sharing_separates_subscription_from_updates() {
        let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
        let subscribe = RequestBody::WorkspaceViewSubscribe(crate::WorkspaceViewSubscribeRequest {
            workspace_id: workspace_id.clone(),
        });
        let unsubscribe =
            RequestBody::WorkspaceViewUnsubscribe(crate::WorkspaceViewUnsubscribeRequest {
                workspace_id: workspace_id.clone(),
            });
        let update = RequestBody::WorkspaceViewUpdate(crate::WorkspaceViewUpdateRequest {
            workspace_id: workspace_id.clone(),
            view: crate::WorkspaceView {
                open_documents: Vec::new(),
                active_path: None,
                active_document_id: None,
            },
        });

        assert_eq!(subscribe.method(), "workspace.view.subscribe");
        assert_eq!(unsubscribe.method(), "workspace.view.unsubscribe");
        assert_eq!(update.method(), "workspace.view.update");
        assert_eq!(
            subscribe.required_capability(),
            Some(capability::WORKSPACE_SYNC)
        );
        assert_eq!(
            unsubscribe.required_capability(),
            Some(capability::WORKSPACE_SYNC)
        );
        assert_eq!(
            update.required_capability(),
            Some(capability::WORKBENCH_WRITE)
        );
        assert_eq!(update.workspace_id(), Some(&workspace_id));
    }

    #[test]
    fn workspace_search_requires_file_read_and_names_its_workspace() {
        let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
        let request = RequestBody::WorkspaceSearch(crate::WorkspaceSearchRequest {
            workspace_id: workspace_id.clone(),
            query: "needle".to_owned(),
        });

        assert_eq!(request.method(), "workspace.search");
        assert_eq!(request.required_capability(), Some(capability::FILES_READ));
        assert_eq!(request.workspace_id(), Some(&workspace_id));
        let encoded = serde_json::to_string(&request).unwrap();
        assert!(encoded.contains(r#""type":"workspace.search""#));
        assert_eq!(
            serde_json::from_str::<RequestBody>(&encoded).unwrap(),
            request
        );
    }

    #[test]
    fn direct_workspace_is_exposed_before_resource_dispatch() {
        let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
        let tree = RequestBody::FileTree(crate::FileTreeRequest {
            workspace_id: workspace_id.clone(),
            path: None,
        });
        assert_eq!(tree.workspace_id(), Some(&workspace_id));
    }

    #[test]
    fn invitation_requests_need_only_the_capability_they_use() {
        let invite = RequestBody::HostInvite(crate::HostInviteRequest::default());
        assert_eq!(invite.method(), "host.invite");
        // 招待は Workspace を切り替えられる Session に限る。
        assert_eq!(invite.required_capability(), Some("workspace.switch"));
        assert_eq!(invite.workspace_id(), None);
        let encoded = serde_json::to_string(&invite).unwrap();
        assert_eq!(encoded, r#"{"type":"host.invite","payload":{}}"#);
        assert_eq!(
            serde_json::from_str::<RequestBody>(&encoded).unwrap(),
            invite
        );
        let addresses = RequestBody::HostAddressList(crate::HostAddressListRequest {});
        assert_eq!(addresses.method(), "host.addresses.list");
        // 接続先の候補は、接続済みの Session なら誰でも要求できる。
        assert_eq!(addresses.required_capability(), None);
    }
}
