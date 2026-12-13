//! `workspace.targets.*` の認可と振り分け。
//!
//! 一覧・選択・作成・破棄・ファイル・port・実行は Terminal と同じく
//! Host 側で閉じた操作で、`sf_host_runtime` の service を通さない。要求は Workspace と
//! Workspace 相対 path だけを運び、応答に Host の絶対 path は載せない。

use serde_json::Value;
use sf_extension_api::v2::{method::MethodEffect, ui};
use sf_host_remote::SessionGrant;
use sf_protocol::wire::{
    ErrorCode, HostV2Panel, HostV2PanelsActionRequest, HostV2PanelsActionResponse,
    HostV2PanelsListResponse, ProtocolError, RequestBody, ResponseBody, WorkspaceId, capability,
};

use crate::BackendHost;
use crate::extension_panels::{check_action, describe_panels, describe_params};

/// Host が扱う `workspace.targets.*` 要求か。振り分け先の判定に使う。
pub(super) fn is_host_handled(body: &RequestBody) -> bool {
    matches!(
        body,
        RequestBody::WorkspaceTargets(_)
            | RequestBody::WorkspaceTargetsSelect(_)
            | RequestBody::WorkspaceTargetsCreate(_)
            | RequestBody::WorkspaceTargetsDestroy(_)
            | RequestBody::WorkspaceTargetsFsRead(_)
            | RequestBody::WorkspaceTargetsFsWrite(_)
            | RequestBody::WorkspaceTargetsPorts(_)
            | RequestBody::WorkspaceTargetsExecStart(_)
            | RequestBody::WorkspaceTargetsExecPoll(_)
            | RequestBody::WorkspaceTargetsExecCancel(_)
    )
}

/// `workspace.targets.*` の認可。対象外の要求は `None`。
pub(super) fn allowed(body: &RequestBody, grant: &SessionGrant) -> Option<bool> {
    let capability = match body {
        RequestBody::WorkspaceTargets(_) | RequestBody::WorkspaceTargetsPorts(_) => {
            // 一覧は Workspace の状態の読み取りとして扱う。
            capability::WORKSPACE_SYNC
        }
        RequestBody::WorkspaceTargetsSelect(_)
        | RequestBody::WorkspaceTargetsCreate(_)
        | RequestBody::WorkspaceTargetsDestroy(_) => {
            // 選択は Workspace ごとの状態を書き換える操作として扱う。
            capability::WORKBENCH_WRITE
        }
        RequestBody::WorkspaceTargetsFsRead(_) => capability::FILES_READ,
        RequestBody::WorkspaceTargetsFsWrite(_) => capability::FILES_WRITE,
        RequestBody::WorkspaceTargetsExecStart(_)
        | RequestBody::WorkspaceTargetsExecPoll(_)
        | RequestBody::WorkspaceTargetsExecCancel(_) => capability::WORKSPACE_TERMINAL,
        _ => return None,
    };
    Some(
        grant
            .capabilities()
            .iter()
            .any(|held| held.as_str() == capability),
    )
}

/// `workspace.targets.*` の振り分け。対象外の要求は `None`。
pub(super) fn dispatch(
    host: &BackendHost,
    workspace: &WorkspaceId,
    body: RequestBody,
) -> Option<ResponseBody> {
    let root = host.workspace_root(workspace);
    let targets = host.targets();
    let response = match body {
        RequestBody::WorkspaceTargets(request) => {
            crate::extension_targets::wire::list(&targets, workspace, request)
        }
        RequestBody::WorkspaceTargetsSelect(request) => {
            crate::extension_targets::wire::select(&targets, workspace, request)
        }
        RequestBody::WorkspaceTargetsCreate(request) => {
            crate::extension_targets::ops::create(&targets, workspace, request)
        }
        RequestBody::WorkspaceTargetsDestroy(request) => {
            crate::extension_targets::ops::destroy(&targets, workspace, request)
        }
        RequestBody::WorkspaceTargetsFsRead(request) => {
            crate::extension_targets::ops::fs_read(&targets, root.as_deref(), workspace, request)
        }
        RequestBody::WorkspaceTargetsFsWrite(request) => {
            crate::extension_targets::ops::fs_write(&targets, root.as_deref(), workspace, request)
        }
        RequestBody::WorkspaceTargetsPorts(request) => {
            crate::extension_targets::ops::ports(&targets, workspace, request)
        }
        RequestBody::WorkspaceTargetsExecStart(request) => {
            crate::extension_targets::exec::wire_start(
                &targets,
                &host.exec_sessions(),
                root.as_deref(),
                workspace,
                request,
            )
        }
        RequestBody::WorkspaceTargetsExecPoll(request) => {
            crate::extension_targets::exec::wire_poll(
                &targets,
                &host.exec_sessions(),
                workspace,
                request,
            )
        }
        RequestBody::WorkspaceTargetsExecCancel(request) => {
            crate::extension_targets::exec::wire_cancel(
                &targets,
                &host.exec_sessions(),
                workspace,
                request,
            )
        }
        _ => return None,
    };
    Some(response)
}

/// `host.v2panels.*` 要求か。振り分け先の判定に使う。
pub(super) fn is_panels_handled(body: &RequestBody) -> bool {
    matches!(
        body,
        RequestBody::HostV2PanelsList(_) | RequestBody::HostV2PanelsAction(_)
    )
}

fn holds(grant: &SessionGrant, capability: &str) -> bool {
    grant
        .capabilities()
        .iter()
        .any(|held| held.as_str() == capability)
}

/// `host.v2panels.*` の認可。対象外の要求は `None`。
pub(super) fn allowed_panels(body: &RequestBody, grant: &SessionGrant) -> Option<bool> {
    let required: &[&str] = match body {
        // 宣言の一覧は読み取り専用で表示に使う。
        RequestBody::HostV2PanelsList(_) => &[capability::EXTENSIONS_READ],
        // 操作は Workspace のファイルを書き換える。拡張を実行できるだけの接続には渡さず、
        // 書き込み権限も要求する。`workspaceRoot` を渡さないことは認可の代わりにならない。
        RequestBody::HostV2PanelsAction(_) => {
            &[capability::EXTENSIONS_EXECUTE, capability::FILES_WRITE]
        }
        _ => return None,
    };
    Some(required.iter().all(|required| holds(grant, required)))
}

/// `host.v2panels.*` の振り分け。対象外の要求は `None`。
///
/// 拡張へ渡す `workspaceRoot` は接続の Workspace から Host が解決する。Client は path を
/// 送れない。参照（宣言の取得と `read` の操作）はファイルの読み取り権限、それ以外の操作は
/// 書き込み権限がある接続にだけ渡し、拡張の権限で Workspace の権限を越えられないようにする。
pub(super) fn dispatch_panels(
    host: &BackendHost,
    grant: &SessionGrant,
    body: RequestBody,
) -> Option<ResponseBody> {
    let root = |required: &str| {
        holds(grant, required)
            .then(|| host.workspace_root(grant.workspace_id()))
            .flatten()
            .and_then(|root| root.to_str().map(str::to_owned))
    };
    match body {
        RequestBody::HostV2PanelsList(_) => {
            Some(panels_list(host, root(capability::FILES_READ).as_deref()))
        }
        RequestBody::HostV2PanelsAction(request) => {
            if request.action == ui::ENVIRONMENT_RESOLVE_METHOD
                || request.action == ui::ENVIRONMENT_DISCARD_METHOD
            {
                return Some(environment_action(host, grant, request));
            }
            let read = host
                .v2_methods()
                .effect(&request.extension_id, &request.action)
                == Some(MethodEffect::Read);
            let required = if read {
                capability::FILES_READ
            } else {
                capability::FILES_WRITE
            };
            Some(panels_action(host, root(required).as_deref(), request))
        }
        _ => None,
    }
}

/// 作業環境の解決と破棄。解決は Host の絶対 path を返すため `host.manage` を要する。
fn environment_action(
    host: &BackendHost,
    grant: &SessionGrant,
    request: HostV2PanelsActionRequest,
) -> ResponseBody {
    let resolve = request.action == ui::ENVIRONMENT_RESOLVE_METHOD;
    let allowed = holds(grant, capability::FILES_WRITE)
        && (!resolve || holds(grant, capability::HOST_MANAGE));
    if !allowed {
        return error(sf_protocol::wire::FORBIDDEN);
    }
    let Some(root) = host
        .workspace_root(grant.workspace_id())
        .and_then(|root| root.to_str().map(str::to_owned))
    else {
        return invalid_request("workspace is not available".to_owned());
    };
    let Some(id) = request.item.filter(|id| !id.is_empty()) else {
        return invalid_request("environment id is required".to_owned());
    };
    if host.v2_methods().specs(&request.extension_id).is_none() {
        return invalid_request("unknown v2 extension".to_owned());
    }
    let params = serde_json::json!({ "id": id, "workspaceRoot": root });
    match call_extension(host, &request.extension_id, &request.action, params) {
        Ok(result) => ResponseBody::HostV2PanelsAction(HostV2PanelsActionResponse {
            needs_confirmation: false,
            result: Some(result),
        }),
        Err(message) => invalid_request(message),
    }
}

/// 接続中の v2 拡張から宣言を集める。1 件の失敗はその拡張だけ落とす。
fn panels_list(host: &BackendHost, workspace_root: Option<&str>) -> ResponseBody {
    // 呼び出しの間は router の lock を持たない（[`call_extension`] を参照）。
    let extension_ids = {
        let targets = host.targets();
        let mut router = match targets.lock() {
            Ok(router) => router,
            Err(_) => return error(sf_protocol::wire::INTERNAL),
        };
        router.purge_closed();
        router.extension_ids()
    };
    let mut panels = Vec::new();
    for extension_id in extension_ids {
        let Ok(result) = call_extension(
            host,
            &extension_id,
            ui::DESCRIBE_METHOD,
            describe_params(workspace_root),
        ) else {
            continue;
        };
        if let Ok(declared) = describe_panels(&result, &extension_id) {
            panels.extend(declared.into_iter().map(|panel| HostV2Panel {
                extension_id: panel.extension_id,
                panel: panel.panel,
                state: panel.state,
                title: panel.title,
                header: panel.header,
                refresh_after_ms: panel.refresh_after_ms,
            }));
        }
    }
    ResponseBody::HostV2PanelsList(HostV2PanelsListResponse { panels })
}

/// パネル操作を拡張の独自メソッドへ送る。
fn panels_action(
    host: &BackendHost,
    workspace_root: Option<&str>,
    request: HostV2PanelsActionRequest,
) -> ResponseBody {
    if request.extension_id.is_empty() || request.action.is_empty() || request.node.is_empty() {
        return invalid_request("extension, action and node are required".to_owned());
    }
    let Some(specs) = host.v2_methods().specs(&request.extension_id) else {
        return invalid_request("unknown v2 extension".to_owned());
    };
    match check_action(
        &specs,
        &request.extension_id,
        &request.action,
        request.confirmed,
    ) {
        Ok(Some(_)) => {
            return ResponseBody::HostV2PanelsAction(HostV2PanelsActionResponse {
                needs_confirmation: true,
                result: None,
            });
        }
        Ok(None) => {}
        Err(message) => return invalid_request(message),
    }
    let params = ui::action_params(
        &request.action,
        &request.node,
        request.item.as_deref(),
        request.value.as_deref(),
        workspace_root,
    );
    match call_extension(host, &request.extension_id, &request.action, params) {
        Ok(result) => ResponseBody::HostV2PanelsAction(HostV2PanelsActionResponse {
            needs_confirmation: false,
            result: Some(result),
        }),
        Err(message) => invalid_request(message),
    }
}

/// 拡張の 1 メソッドを呼ぶ。呼び出しの間は router の lock を持たない。
///
/// 応答待ちの間に拡張が `sf.target.*` を Host へ送ると、[`crate::TargetHostRoutes`]
/// が同じ router を取り直す。lock を保持したまま待つと、そこで止まる。
fn call_extension(
    host: &BackendHost,
    extension: &str,
    method: &str,
    params: Value,
) -> Result<Value, String> {
    let targets = host.targets();
    let mut transport = targets
        .lock()
        .map_err(|_| "target router is unavailable".to_owned())?
        .take_transport(extension)?;
    let result = transport.call(method, params);
    // 取り出した接続は必ず戻す。戻せない場合（lock の毒）は接続を捨てる。
    if let Ok(mut router) = targets.lock() {
        router.restore_transport(extension, transport);
    }
    result
}

fn error(code: &str) -> ResponseBody {
    ResponseBody::Error(ProtocolError::new(
        ErrorCode::try_new(code).expect("built-in error code"),
    ))
}

fn invalid_request(message: String) -> ResponseBody {
    ResponseBody::Error(
        ProtocolError::new(
            ErrorCode::try_new(sf_protocol::wire::INVALID_REQUEST).expect("built-in error code"),
        )
        .with_detail(message),
    )
}
