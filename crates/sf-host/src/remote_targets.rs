//! `workspace.targets.*` の認可と振り分け。
//!
//! 一覧・選択・作成・破棄・ファイル・port・実行は Terminal と同じく
//! Host 側で閉じた操作で、`sf_host_runtime` の service を通さない。要求は Workspace と
//! Workspace 相対 path だけを運び、応答に Host の絶対 path は載せない。

use sf_host_remote::SessionGrant;
use sf_protocol::wire::{RequestBody, ResponseBody, WorkspaceId, capability};

use crate::BackendHost;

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
