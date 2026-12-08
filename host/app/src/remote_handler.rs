use crate::dispatch_error::public_dispatch_error;
use crate::remote_targets;
use crate::{BackendHost, InvitationMaterial, InviteListener};
use host_remote::{
    BackendRemoteHandler, RemoteRequestHandler, RemoteResponseFuture, RemoteSubscriptionFuture,
    SessionGrant, SharedRemoteAuth,
};
use host_runtime::{BackendServiceError, BackendSession, BackendStateError};
use protocol_wire::*;
use std::{path::Path, sync::Arc};

mod invite;

pub struct HostRemoteHandler {
    host: BackendHost,
    inner: BackendRemoteHandler,
    auth: Option<SharedRemoteAuth>,
    invitation: Option<Arc<InvitationMaterial>>,
    listener: Option<Arc<InviteListener>>,
}
impl HostRemoteHandler {
    pub fn new(host: BackendHost) -> Self {
        let inner = BackendRemoteHandler::new(host.service())
            .with_path_extensions(host.path_extension_ids());
        Self {
            host,
            inner,
            auth: None,
            invitation: None,
            listener: None,
        }
    }

    /// managed Host が所有する認証サービスを管理操作へ公開する。
    pub fn with_auth(mut self, auth: SharedRemoteAuth) -> Self {
        self.auth = Some(auth);
        self
    }

    /// 待受開始後に確定した案内先を、招待の材料として公開する。
    pub fn with_invitation(mut self, invitation: Arc<InvitationMaterial>) -> Self {
        self.invitation = Some(invitation);
        self
    }

    /// 招待の発行に合わせて開く、loopback 以外の待受を公開する。
    pub fn with_listener(mut self, listener: Arc<InviteListener>) -> Self {
        self.listener = Some(listener);
        self
    }
}
impl RemoteRequestHandler for HostRemoteHandler {
    fn handle(&self, grant: SessionGrant, request: RequestEnvelope) -> RemoteResponseFuture<'_> {
        // 拡張イベントの発行は extension_id を呼び出し元が自由に選べる。extensions.execute
        // だけを条件にすると、Web のように git 能力を持たない Session が `snowfairy.git` を
        // 名乗って Git UI を騙せるため、wire からの発行は host.manage に限る。
        // 拡張自身は broker（extension.event.v1.publish）から発行するので影響しない (#491)。
        if matches!(request.body, RequestBody::HostExtensionEvent(_)) {
            let allowed = grant
                .capabilities()
                .iter()
                .any(|capability| capability.as_str() == capability::HOST_MANAGE);
            if !allowed {
                let id = request.request_id.clone();
                return Box::pin(async move {
                    ResponseEnvelope {
                        request_id: id,
                        body: error(FORBIDDEN),
                    }
                });
            }
            // Git 拡張のイベントは拡張ホストの broker だけが発行する。wire の
            // 発行口は host.manage に限っているため、Client が snowfairy.git を名乗って
            // Git UI に任意の status を流すことはできない。
            return self.inner.handle(grant, request);
        }
        if !matches!(
            request.body,
            RequestBody::HostRegister(_)
                | RequestBody::HostWorktree(_)
                | RequestBody::HostInvite(_)
                | RequestBody::HostAddressList(_)
                | RequestBody::HostDeviceList(_)
                | RequestBody::HostDeviceRevoke(_)
                | RequestBody::HostExtensions(_)
                | RequestBody::HostExtensionSetEnabled(_)
                | RequestBody::HostExtensionCapabilities(_)
                | RequestBody::HostExtensionSetCapability(_)
                | RequestBody::HostExtensionDispatch(_)
                | RequestBody::DocumentRelocate(_)
                | RequestBody::Terminal(_)
        ) && !remote_targets::is_host_handled(&request.body)
            && !remote_targets::is_panels_handled(&request.body)
        {
            return self.inner.handle(grant, request);
        }
        let host = self.host.clone();
        let auth = self.auth.clone();
        let invitation = self.invitation.clone();
        let listener = self.listener.clone();
        Box::pin(async move {
            let id = request.request_id.clone();
            // 拡張の宣言は通常の Client が表示に使う。`host.manage` は要求せず、
            // 読み取り専用の capability だけで許可する。
            let allowed = if matches!(
                request.body,
                RequestBody::HostExtensions(_) | RequestBody::HostExtensionCapabilities(_)
            ) {
                grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::EXTENSIONS_READ)
            } else if matches!(request.body, RequestBody::HostExtensionDispatch(_)) {
                grant.capabilities().iter().any(|capability| {
                    matches!(
                        capability.as_str(),
                        capability::EXTENSIONS_EXECUTE | capability::HOST_MANAGE
                    )
                })
            } else if matches!(request.body, RequestBody::Terminal(_)) {
                grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::WORKSPACE_TERMINAL)
            } else if let Some(ok) = remote_targets::allowed(&request.body, &grant) {
                ok
            } else if let Some(ok) = remote_targets::allowed_panels(&request.body, &grant) {
                ok
            } else if matches!(
                request.body,
                RequestBody::HostExtensionSetEnabled(_)
                    | RequestBody::HostExtensionSetCapability(_)
            ) {
                grant.capabilities().iter().any(|capability| {
                    matches!(
                        capability.as_str(),
                        capability::EXTENSIONS_MANAGE | capability::HOST_MANAGE
                    )
                })
            } else if matches!(request.body, RequestBody::HostInvite(_)) {
                // 招待は Workspace を切り替えられる Session に限る。Workspace に閉じた
                // ゲストが切り替え可能な招待を発行すると、範囲外の Workspace へ広げられる。
                grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::WORKSPACES_SWITCH)
            } else if matches!(request.body, RequestBody::HostAddressList(_)) {
                // 接続先の候補は、認証済みで接続中の Session なら誰でも要求できる。
                true
            } else {
                let owner = grant
                    .capabilities()
                    .iter()
                    .any(|capability| capability.as_str() == capability::HOST_MANAGE);
                owner
                    || (matches!(request.body, RequestBody::HostRegister(_))
                        && grant.capabilities().iter().any(|capability| {
                            capability.as_str() == capability::WORKSPACES_REGISTER
                        }))
            };
            if !allowed {
                return ResponseEnvelope {
                    request_id: id,
                    body: error(FORBIDDEN),
                };
            }
            // 招待を発行するときだけ loopback 以外の待受を開く。候補は待受の確定後に作る。
            if matches!(request.body, RequestBody::HostInvite(_))
                && let Err(body) = invite::open(listener.as_ref()).await
            {
                return ResponseEnvelope {
                    request_id: id,
                    body,
                };
            }
            let body = tokio::task::spawn_blocking(move || {
                match request.body {
                    RequestBody::HostDeviceList(_) => {
                        let Some(auth) = auth else {
                            return error(UNSUPPORTED);
                        };
                        let Ok(auth) = auth.lock() else {
                            return error(INTERNAL);
                        };
                        let current_client = auth.session_client_id(grant.session_id());
                        let devices = auth
                            .devices()
                            .into_iter()
                            .map(|device| {
                                let is_current = current_client == Some(device.client_id.as_str());
                                HostDevice {
                                    id: device.id,
                                    client_id: device.client_id,
                                    name: device.name,
                                    kind: device.kind,
                                    status: match device.status {
                                        host_runtime::DeviceStatus::Pending => "pending",
                                        host_runtime::DeviceStatus::Approved => "approved",
                                        host_runtime::DeviceStatus::Revoked => "revoked",
                                    }
                                    .to_owned(),
                                    last_seen_at: device.last_seen_at,
                                    is_current,
                                }
                            })
                            .collect();
                        ResponseBody::HostDeviceList(HostDeviceListResponse { devices })
                    }
                    RequestBody::HostDeviceRevoke(request) => {
                        let Some(auth) = auth else {
                            return error(UNSUPPORTED);
                        };
                        let Ok(mut auth) = auth.lock() else {
                            return error(INTERNAL);
                        };
                        // 自身の端末を失効させると Host 管理 credential を失い、
                        // 再起動まで操作できなくなるため Host 側でも拒否する。
                        let current = auth
                            .session_client_id(grant.session_id())
                            .map(str::to_owned);
                        if let Some(current) = current
                            && auth.devices().iter().any(|device| {
                                device.id == request.device_id && device.client_id == current
                            })
                        {
                            return error(INVALID_REQUEST);
                        }
                        match auth.revoke_device_and_persist(&request.device_id) {
                            Ok(revoked) => {
                                ResponseBody::HostDeviceRevoke(HostDeviceRevokeResponse { revoked })
                            }
                            Err(_) => error(INTERNAL),
                        }
                    }
                    RequestBody::HostInvite(request) => invite::invite(
                        auth,
                        invitation,
                        listener,
                        request.address,
                        grant.workspace_id(),
                    ),
                    RequestBody::HostAddressList(_) => invite::addresses(invitation),
                    RequestBody::HostExtensions(_) => match host.extensions() {
                        Ok(list) => ResponseBody::HostExtensions(list),
                        Err(message) => web_error(message),
                    },
                    RequestBody::HostExtensionCapabilities(request) => {
                        match host.extension_capabilities(&request.id) {
                            Ok(response) => ResponseBody::HostExtensionCapabilities(response),
                            Err(message) => web_error(message),
                        }
                    }
                    RequestBody::HostExtensionSetCapability(request) => {
                        match host.set_extension_capability(&request) {
                            Ok(response) => ResponseBody::HostExtensionSetCapability(response),
                            Err(message) => web_error(message),
                        }
                    }
                    RequestBody::HostExtensionDispatch(request) => {
                        // payload の `workspace_id` / `root` は Host が補う。認可と実行で
                        // 同じ要求を使わないと、呼び出し元が送った値で能力判定だけを
                        // 通し、実際には別 Workspace を操作できてしまう。
                        let request =
                            match host.normalize_dispatch_request(&request, grant.workspace_id()) {
                                Ok(request) => request,
                                Err(message) => return web_error(public_dispatch_error(&message)),
                            };
                        // 拡張 package の能力承認に加え、呼び出し元 Session がその能力を
                        // 持つことを要求する。read 無しの Session に status、write 無しの
                        // Session に変更操作を許さない（イベント redaction と同じ境界）。
                        if let Ok(Some(required)) = host.dispatch_capability(&request)
                            && !grant
                                .capabilities()
                                .iter()
                                .any(|capability| capability.as_str() == required)
                        {
                            return web_error(format!("{required} is not granted to this session"));
                        }
                        // 絶対 path を返す操作は package の宣言（manage_operations）から読み、
                        // Session に `host.manage` まで要求する。Host は操作名を持たない。
                        if let Ok(true) = host.requires_manage(&request.id, &request.operation)
                            && !grant
                                .capabilities()
                                .iter()
                                .any(|capability| capability.as_str() == capability::HOST_MANAGE)
                        {
                            return error(FORBIDDEN);
                        }
                        match host.dispatch_extension(
                            &request,
                            grant.session_id(),
                            grant.workspace_id(),
                        ) {
                            Ok(response) => ResponseBody::HostExtensionDispatch(response),
                            Err(message) => web_error(public_dispatch_error(&message)),
                        }
                    }
                    RequestBody::Terminal(request) => crate::host_terminals::dispatch(
                        &host,
                        grant.session_id(),
                        grant.workspace_id(),
                        request,
                    ),
                    body @ (RequestBody::WorkspaceTargets(_)
                    | RequestBody::WorkspaceTargetsSelect(_)
                    | RequestBody::WorkspaceTargetsCreate(_)
                    | RequestBody::WorkspaceTargetsDestroy(_)
                    | RequestBody::WorkspaceTargetsFsRead(_)
                    | RequestBody::WorkspaceTargetsFsWrite(_)
                    | RequestBody::WorkspaceTargetsPorts(_)
                    | RequestBody::WorkspaceTargetsExecStart(_)
                    | RequestBody::WorkspaceTargetsExecPoll(_)
                    | RequestBody::WorkspaceTargetsExecCancel(_)) => {
                        remote_targets::dispatch(&host, grant.workspace_id(), body)
                            .unwrap_or_else(|| error(INTERNAL))
                    }
                    body @ (RequestBody::HostV2PanelsList(_)
                    | RequestBody::HostV2PanelsAction(_)) => {
                        remote_targets::dispatch_panels(&host, body)
                            .unwrap_or_else(|| error(INTERNAL))
                    }
                    RequestBody::HostExtensionSetEnabled(request) => {
                        if host_extensions_entry::ExtensionPackageId::try_new(&request.id).is_err()
                        {
                            return error(INVALID_REQUEST);
                        }
                        match host.set_extension_enabled(&request.id, request.enabled) {
                            Ok(Some(_)) => ResponseBody::HostExtensionSetEnabled(
                                HostExtensionSetEnabledResponse {
                                    id: request.id,
                                    enabled: request.enabled,
                                },
                            ),
                            Ok(None) => error(NOT_FOUND),
                            Err(message) => web_error(message),
                        }
                    }
                    RequestBody::HostWorktree(worktree) => {
                        // worktree の解決は git 拡張への汎用 dispatch 経由。
                        match host.worktree_path(
                            grant.session_id(),
                            grant.workspace_id(),
                            &worktree,
                        ) {
                            Ok(path) => match path.to_str() {
                                Some(path) => ResponseBody::HostWorktree(path.to_owned()),
                                None => error(INVALID_PATH),
                            },
                            Err(_) => error(NOT_FOUND),
                        }
                    }
                    RequestBody::HostRegister(input) => {
                        let root = Path::new(&input.root);
                        if !root.is_absolute() {
                            return error(INVALID_PATH);
                        }
                        match host.register_workspace(root) {
                            Ok(workspace_id) => ResponseBody::HostRegister(WorkspaceSummary {
                                workspace_id,
                                name: root
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            }),
                            Err(problem) => service_error(problem),
                        }
                    }
                    RequestBody::DocumentRelocate(input) => {
                        // 管理権限に加え、移動元sessionがこのDocumentへattachしていることを確認。
                        let inspected = host.service().dispatch(
                            BackendSession::new(
                                grant.session_id().clone(),
                                grant.workspace_id().clone(),
                            ),
                            RequestEnvelope {
                                request_id: request.request_id,
                                body: RequestBody::DocumentInspect(DocumentInspectRequest {
                                    document_id: input.document_id.clone(),
                                }),
                            },
                        );
                        match inspected {
                            Ok(response)
                                if matches!(response.body, ResponseBody::DocumentInspect(_)) => {}
                            Ok(response) => return response.body,
                            Err(problem) => return service_error(problem),
                        }
                        match host.service().relocate_document(
                            grant.workspace_id().clone(),
                            input.destination_workspace,
                            input.document_id.clone(),
                            input.base_revision,
                            input.path,
                        ) {
                            Ok(()) => ResponseBody::DocumentRelocate(DocumentCloseResponse {
                                document_id: input.document_id,
                            }),
                            Err(problem) => service_error(problem),
                        }
                    }
                    _ => error(INTERNAL),
                }
            })
            .await
            .unwrap_or_else(|_| error(INTERNAL));
            ResponseEnvelope {
                request_id: id,
                body,
            }
        })
    }
    fn subscribe(&self, grant: SessionGrant) -> RemoteSubscriptionFuture<'_> {
        self.inner.subscribe(grant)
    }
    fn disconnect(&self, grant: &SessionGrant) {
        self.host
            .extension_session_disconnected(grant.session_id(), grant.workspace_id());
        // PTY は残し、切断した接続の操作権だけを解放して再アタッチできるようにする。
        if let Err(error) = self
            .host
            .terminals_service()
            .release_session(grant.session_id().as_str())
        {
            eprintln!("Terminal の操作権を解放できません: {error}");
        }
        self.inner.disconnect(grant);
    }
}
pub(super) fn error(code: &str) -> ResponseBody {
    ResponseBody::Error(ProtocolError::new(
        ErrorCode::try_new(code).expect("built-in error"),
    ))
}

fn web_error(message: String) -> ResponseBody {
    ResponseBody::Error(
        ProtocolError::new(ErrorCode::try_new(INTERNAL).expect("built-in error"))
            .with_detail(message),
    )
}
fn service_error(problem: BackendServiceError) -> ResponseBody {
    match problem {
        BackendServiceError::State(BackendStateError::RevisionConflict(conflict)) => {
            ResponseBody::Error(ProtocolError::revision_conflict(conflict))
        }
        BackendServiceError::State(BackendStateError::Document(problem))
            if problem.kind() == protocol_types::document::DocumentErrorKind::Conflict =>
        {
            error("document_conflict")
        }
        _ => error(INTERNAL),
    }
}
