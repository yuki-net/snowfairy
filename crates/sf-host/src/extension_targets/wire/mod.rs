//! Client からの実行ターゲットの一覧・選択。
//!
//! Terminal と同じく Host 側で閉じた操作なので、`sf_host_runtime` の service を通さず
//! ここで完結する。一覧は台帳の現在値で、選択は Workspace ごとの状態を書き換える。

use std::sync::{Arc, Mutex};

use sf_extension_api::v2::target::TargetStatus;
use sf_protocol::wire::{
    ErrorCode, ProtocolError, ResponseBody, WorkspaceId, WorkspaceTarget, WorkspaceTargetStatus,
    WorkspaceTargetsListRequest, WorkspaceTargetsResponse, WorkspaceTargetsSelectRequest,
};

use super::TargetRouter;

/// 台帳の共有ハンドル。`BackendHost::targets()` が返すもの。
type Targets = Arc<Mutex<TargetRouter>>;

/// `workspace.targets.list`。
pub(crate) fn list(
    targets: &Targets,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsListRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    match catalog(targets, workspace) {
        Ok(response) => ResponseBody::WorkspaceTargets(response),
        Err(message) => internal(message),
    }
}

/// `workspace.targets.select`。選択後の一覧をそのまま返す。
pub(crate) fn select(
    targets: &Targets,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsSelectRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    {
        let mut router = match targets.lock() {
            Ok(router) => router,
            Err(_) => return error(sf_protocol::wire::INTERNAL),
        };
        router.purge_closed();
        if let Err(message) = router.select(workspace.as_str(), &request.target_id) {
            // 未知・停止中のターゲットは Client の指定誤りとして返す。
            return invalid_request(message);
        }
    }
    match catalog(targets, workspace) {
        Ok(response) => ResponseBody::WorkspaceTargetsSelect(response),
        Err(message) => internal(message),
    }
}

fn catalog(targets: &Targets, workspace: &WorkspaceId) -> Result<WorkspaceTargetsResponse, String> {
    let mut router = targets
        .lock()
        .map_err(|_| "target registry is unavailable".to_owned())?;
    // 接続の切れた拡張のターゲットを、一覧に出す前に落とす。
    router.purge_closed();
    let selected = router.selected(workspace.as_str()).to_owned();
    let targets = router
        .catalog()
        .into_iter()
        .map(|entry| WorkspaceTarget {
            selected: entry.target.target_id == selected,
            id: entry.target.target_id,
            label: entry.target.label,
            kind: entry.target.kind,
            status: wire_status(entry.target.status),
            extension: entry.extension,
        })
        .collect();
    Ok(WorkspaceTargetsResponse {
        workspace_id: workspace.clone(),
        targets,
    })
}

fn wire_status(status: TargetStatus) -> WorkspaceTargetStatus {
    match status {
        TargetStatus::Starting => WorkspaceTargetStatus::Starting,
        TargetStatus::Ready => WorkspaceTargetStatus::Ready,
        TargetStatus::Stopped => WorkspaceTargetStatus::Stopped,
        TargetStatus::Failed => WorkspaceTargetStatus::Failed,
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
            ErrorCode::try_new(sf_protocol::wire::INVALID_REQUEST).expect("built-in error code"),
        )
        .with_detail(message),
    )
}

fn internal(message: String) -> ResponseBody {
    ResponseBody::Error(
        ProtocolError::new(
            ErrorCode::try_new(sf_protocol::wire::INTERNAL).expect("built-in error code"),
        )
        .with_detail(message),
    )
}

#[cfg(test)]
mod tests;
