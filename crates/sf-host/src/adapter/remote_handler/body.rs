use super::*;

/// 権限確認済みの Host 側要求を処理する。
pub(super) fn privileged(
    request: RequestEnvelope,
    host: BackendHost,
    auth: Option<SharedRemoteAuth>,
    invitation: Option<Arc<InvitationMaterial>>,
    listener: Option<Arc<InviteListener>>,
    grant: SessionGrant,
) -> ResponseBody {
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
                            sf_host_runtime::DeviceStatus::Pending => "pending",
                            sf_host_runtime::DeviceStatus::Approved => "approved",
                            sf_host_runtime::DeviceStatus::Revoked => "revoked",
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
                && auth
                    .devices()
                    .iter()
                    .any(|device| device.id == request.device_id && device.client_id == current)
            {
                return error(INVALID_REQUEST);
            }
            match auth.revoke_device_and_persist(&request.device_id) {
                Ok(revoked) => ResponseBody::HostDeviceRevoke(HostDeviceRevokeResponse { revoked }),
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
            let request = match host.normalize_dispatch_request(&request, grant.workspace_id()) {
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
            match host.dispatch_extension(&request, grant.session_id(), grant.workspace_id()) {
                Ok(response) => ResponseBody::HostExtensionDispatch(response),
                Err(message) => web_error(public_dispatch_error(&message)),
            }
        }
        RequestBody::Terminal(request) => crate::adapter::host_terminals::dispatch(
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
        body @ (RequestBody::HostV2PanelsList(_) | RequestBody::HostV2PanelsAction(_)) => {
            remote_targets::dispatch_panels(&host, &grant, body).unwrap_or_else(|| error(INTERNAL))
        }
        RequestBody::HostExtensionSetEnabled(request) => {
            if sf_host_extensions::ExtensionPackageId::try_new(&request.id).is_err() {
                return error(INVALID_REQUEST);
            }
            match host.set_extension_enabled(&request.id, request.enabled) {
                Ok(Some(_)) => {
                    ResponseBody::HostExtensionSetEnabled(HostExtensionSetEnabledResponse {
                        id: request.id,
                        enabled: request.enabled,
                    })
                }
                Ok(None) => error(NOT_FOUND),
                Err(message) => web_error(message),
            }
        }
        RequestBody::HostWorktree(worktree) => {
            // worktree の解決は git 拡張への汎用 dispatch 経由。
            match host.worktree_path(grant.session_id(), grant.workspace_id(), &worktree) {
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
                BackendSession::new(grant.session_id().clone(), grant.workspace_id().clone()),
                RequestEnvelope {
                    request_id: request.request_id,
                    body: RequestBody::DocumentInspect(DocumentInspectRequest {
                        document_id: input.document_id.clone(),
                    }),
                },
            );
            match inspected {
                Ok(response) if matches!(response.body, ResponseBody::DocumentInspect(_)) => {}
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
}
