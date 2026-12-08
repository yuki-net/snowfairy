//! `workspace.targets.*` の認可と振り分け。
//!
//! 一覧・選択・作成・破棄・ファイル・port・実行は Terminal と同じく
//! Host 側で閉じた操作で、`host_runtime` の service を通さない。要求は Workspace と
//! Workspace 相対 path だけを運び、応答に Host の絶対 path は載せない。

use host_remote::SessionGrant;
use protocol_extension_api::v2::ui;
use protocol_wire::{
    ErrorCode, HostV2Panel, HostV2PanelsActionRequest, HostV2PanelsActionResponse,
    HostV2PanelsListRequest, HostV2PanelsListResponse, ProtocolError, RequestBody, ResponseBody,
    WorkspaceId, capability,
};

use crate::BackendHost;
use crate::extension_panels::{check_action, describe_panels};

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

/// `host.v2panels.*` の認可。対象外の要求は `None`。
pub(super) fn allowed_panels(body: &RequestBody, grant: &SessionGrant) -> Option<bool> {
    let capability = match body {
        // 宣言の一覧は読み取り専用で表示に使う。
        RequestBody::HostV2PanelsList(_) => capability::EXTENSIONS_READ,
        RequestBody::HostV2PanelsAction(_) => capability::EXTENSIONS_EXECUTE,
        _ => return None,
    };
    Some(
        grant
            .capabilities()
            .iter()
            .any(|held| held.as_str() == capability),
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

/// `host.v2panels.*` 要求か。振り分け先の判定に使う。
pub(super) fn is_panels_handled(body: &RequestBody) -> bool {
    matches!(
        body,
        RequestBody::HostV2PanelsList(_) | RequestBody::HostV2PanelsAction(_)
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

/// `host.v2panels.*` の振り分け。対象外の要求は `None`。
pub(super) fn dispatch_panels(host: &BackendHost, body: RequestBody) -> Option<ResponseBody> {
    let response = match body {
        RequestBody::HostV2PanelsList(request) => panels_list(host, request),
        RequestBody::HostV2PanelsAction(request) => panels_action(host, request),
        _ => return None,
    };
    Some(response)
}

/// 接続中の v2 拡張から宣言を集める。1 件の失敗はその拡張だけ落とす。
fn panels_list(host: &BackendHost, _request: HostV2PanelsListRequest) -> ResponseBody {
    let targets = host.targets();
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(protocol_wire::INTERNAL),
    };
    router.purge_closed();
    let mut panels = Vec::new();
    for extension_id in router.extension_ids() {
        let result = match router.extension_call(
            &extension_id,
            ui::DESCRIBE_METHOD,
            serde_json::json!({}),
        ) {
            Ok(result) => result,
            Err(_) => continue,
        };
        match describe_panels(&result, &extension_id) {
            Ok(declared) => panels.extend(declared.into_iter().map(|(panel, state)| HostV2Panel {
                extension_id: extension_id.clone(),
                panel,
                state,
            })),
            Err(_) => continue,
        }
    }
    ResponseBody::HostV2PanelsList(HostV2PanelsListResponse { panels })
}

/// パネル操作を拡張の独自メソッドへ送る。
fn panels_action(host: &BackendHost, request: HostV2PanelsActionRequest) -> ResponseBody {
    if request.extension_id.is_empty() || request.action.is_empty() || request.node.is_empty() {
        return invalid_request("extension, action and node are required".to_owned());
    }
    let specs = match host.v2_methods().specs(&request.extension_id) {
        Some(specs) => specs,
        None => return invalid_request("unknown v2 extension".to_owned()),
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
    );
    let targets = host.targets();
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(protocol_wire::INTERNAL),
    };
    match router.extension_call(&request.extension_id, &request.action, params) {
        Ok(result) => ResponseBody::HostV2PanelsAction(HostV2PanelsActionResponse {
            needs_confirmation: false,
            result: Some(result),
        }),
        Err(message) => invalid_request(message),
    }
}

fn error(code: &str) -> ResponseBody {
    ResponseBody::Error(ProtocolError::new(
        ErrorCode::try_new(code).expect("built-in error code"),
    ))
}

fn invalid_request(message: String) -> ResponseBody {
    ResponseBody::Error(
        ProtocolError::new(
            ErrorCode::try_new(protocol_wire::INVALID_REQUEST).expect("built-in error code"),
        )
        .with_detail(message),
    )
}
