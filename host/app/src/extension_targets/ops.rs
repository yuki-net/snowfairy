//! 選択中ターゲットの作成・破棄・ファイル・port 操作の振り分け。
//!
//! 一覧・選択（`wire.rs`）と同じく Host 側で閉じた操作で、要求は Workspace と
//! Workspace 相対 path だけを運ぶ。ローカル実行は Host のファイルシステムを直接使い、
//! 拡張のターゲットは `sf.target.*` へ流す。

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use sf_extension_api::v2::target::{TargetDescriptor, TargetStatus};
use sf_protocol::wire::{
    ErrorCode, ProtocolError, ResponseBody, WorkspaceId, WorkspaceTarget, WorkspaceTargetPort,
    WorkspaceTargetStatus, WorkspaceTargetsCreateRequest, WorkspaceTargetsCreateResponse,
    WorkspaceTargetsDestroyRequest, WorkspaceTargetsDestroyResponse, WorkspaceTargetsFsReadRequest,
    WorkspaceTargetsFsReadResponse, WorkspaceTargetsFsWriteRequest,
    WorkspaceTargetsFsWriteResponse, WorkspaceTargetsPortsRequest, WorkspaceTargetsPortsResponse,
};

use super::{
    TargetRoute, TargetRouter,
    exec::{decode_base64, encode_base64, resolve_within},
};

/// 台帳の共有ハンドル。`BackendHost::targets()` が返すもの。
type Targets = Arc<Mutex<TargetRouter>>;

/// `workspace.targets.create`。提供元の選択 UI は未着手のため、接続済み拡張のうち
/// ID 順で最初のものへ送る暫定規則（`TargetRouter::create` と同じ）。
pub(crate) fn create(
    targets: &Targets,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsCreateRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    if request.kind.is_empty() {
        return invalid_request("kind is required".to_owned());
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    router.purge_closed();
    match router.create(&request.kind, request.label.as_deref()) {
        Ok(created) => {
            let selected = router.selected(workspace.as_str()).to_owned();
            let extension = router.provider_of(&created.target_id).map(str::to_owned);
            ResponseBody::WorkspaceTargetsCreate(WorkspaceTargetsCreateResponse {
                workspace_id: workspace.clone(),
                target: wire_target(created, extension, &selected),
            })
        }
        Err(message) => invalid_request(message),
    }
}

/// `workspace.targets.destroy`。
pub(crate) fn destroy(
    targets: &Targets,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsDestroyRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    if request.target_id == super::LOCAL_TARGET_ID {
        return invalid_request("the local target cannot be destroyed".to_owned());
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    router.purge_closed();
    match router.destroy(&request.target_id) {
        Ok(()) => ResponseBody::WorkspaceTargetsDestroy(WorkspaceTargetsDestroyResponse {
            workspace_id: workspace.clone(),
        }),
        Err(message) => invalid_request(message),
    }
}

/// `workspace.targets.fs.read`。
pub(crate) fn fs_read(
    targets: &Targets,
    root: Option<&Path>,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsFsReadRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    let (route, target_id) = match selected_route(targets, workspace) {
        Ok(selection) => selection,
        Err(()) => return error(sf_protocol::wire::INTERNAL),
    };
    if route == TargetRoute::Local {
        let Some(root) = root else {
            return error(sf_protocol::wire::WORKSPACE_UNAVAILABLE);
        };
        return match read_local_file(root, &request.path) {
            Ok(bytes) => ResponseBody::WorkspaceTargetsFsRead(WorkspaceTargetsFsReadResponse {
                workspace_id: workspace.clone(),
                path: request.path,
                bytes_base64: encode_base64(&bytes),
            }),
            Err(message) => invalid_request(message),
        };
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    match router.fs_read(&target_id, &request.path) {
        Ok(result) => ResponseBody::WorkspaceTargetsFsRead(WorkspaceTargetsFsReadResponse {
            workspace_id: workspace.clone(),
            path: result.path,
            bytes_base64: result.bytes_base64,
        }),
        Err(message) => invalid_request(message),
    }
}

/// `workspace.targets.fs.write`。
pub(crate) fn fs_write(
    targets: &Targets,
    root: Option<&Path>,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsFsWriteRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    let bytes = match decode_base64(&request.bytes_base64) {
        Ok(bytes) => bytes,
        Err(message) => return invalid_request(message),
    };
    let (route, target_id) = match selected_route(targets, workspace) {
        Ok(selection) => selection,
        Err(()) => return error(sf_protocol::wire::INTERNAL),
    };
    if route == TargetRoute::Local {
        let Some(root) = root else {
            return error(sf_protocol::wire::WORKSPACE_UNAVAILABLE);
        };
        return match write_local_file(root, &request.path, &bytes) {
            Ok(()) => ResponseBody::WorkspaceTargetsFsWrite(WorkspaceTargetsFsWriteResponse {
                workspace_id: workspace.clone(),
            }),
            Err(message) => invalid_request(message),
        };
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    match router.fs_write(&target_id, &request.path, &request.bytes_base64) {
        Ok(()) => ResponseBody::WorkspaceTargetsFsWrite(WorkspaceTargetsFsWriteResponse {
            workspace_id: workspace.clone(),
        }),
        Err(message) => invalid_request(message),
    }
}

/// `workspace.targets.ports`。ローカル実行は公開 port を持たない。
pub(crate) fn ports(
    targets: &Targets,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsPortsRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    let (route, target_id) = match selected_route(targets, workspace) {
        Ok(selection) => selection,
        Err(()) => return error(sf_protocol::wire::INTERNAL),
    };
    if route == TargetRoute::Local {
        return ResponseBody::WorkspaceTargetsPorts(WorkspaceTargetsPortsResponse {
            workspace_id: workspace.clone(),
            ports: Vec::new(),
        });
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    match router.ports(&target_id) {
        Ok(ports) => ResponseBody::WorkspaceTargetsPorts(WorkspaceTargetsPortsResponse {
            workspace_id: workspace.clone(),
            ports: ports
                .into_iter()
                .map(|port| WorkspaceTargetPort {
                    port: port.port,
                    protocol: port.protocol,
                    address: port.address,
                    label: port.label,
                })
                .collect(),
        }),
        Err(message) => invalid_request(message),
    }
}

/// 選択中のターゲット。接続の切れた拡張は一覧に出す前に落とす。
/// lock に失敗したら `Err(())`（呼び出し側が `INTERNAL` へ写す）。
pub(crate) fn selected_route(
    targets: &Targets,
    workspace: &WorkspaceId,
) -> Result<(TargetRoute, String), ()> {
    let mut router = targets.lock().map_err(|_| ())?;
    router.purge_closed();
    let selected = router.selected(workspace.as_str()).to_owned();
    Ok((router.route(workspace.as_str()), selected))
}

fn wire_target(
    target: TargetDescriptor,
    extension: Option<String>,
    selected: &str,
) -> WorkspaceTarget {
    WorkspaceTarget {
        selected: target.target_id == selected,
        id: target.target_id,
        label: target.label,
        kind: target.kind,
        status: wire_status(target.status),
        extension,
    }
}

fn wire_status(status: TargetStatus) -> WorkspaceTargetStatus {
    match status {
        TargetStatus::Starting => WorkspaceTargetStatus::Starting,
        TargetStatus::Ready => WorkspaceTargetStatus::Ready,
        TargetStatus::Stopped => WorkspaceTargetStatus::Stopped,
        TargetStatus::Failed => WorkspaceTargetStatus::Failed,
    }
}

/// ローカル実行のファイル読み取り。root 外への脱出は拒否する。
fn read_local_file(root: &Path, path: &str) -> Result<Vec<u8>, String> {
    let resolved = resolve_within(root, path)?;
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace root is unavailable".to_owned())?;
    let canonical = resolved
        .canonicalize()
        .map_err(|_| format!("cannot read {path}"))?;
    if !canonical.starts_with(&canonical_root) {
        return Err("path must stay inside the workspace".to_owned());
    }
    std::fs::read(&canonical).map_err(|_| format!("cannot read {path}"))
}

/// ローカル実行のファイル書き込み。root 外への脱出は拒否する。
fn write_local_file(root: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let resolved = resolve_within(root, path)?;
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace root is unavailable".to_owned())?;
    let parent = resolved
        .parent()
        .ok_or_else(|| format!("cannot write {path}"))?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|_| format!("cannot write {path}"))?;
    if !canonical_parent.starts_with(&canonical_root) {
        return Err("path must stay inside the workspace".to_owned());
    }
    if let Some(name) = resolved.file_name() {
        let candidate = canonical_parent.join(name);
        if !candidate.starts_with(&canonical_root) {
            return Err("path must stay inside the workspace".to_owned());
        }
        std::fs::write(&candidate, bytes).map_err(|_| format!("cannot write {path}"))?;
        return Ok(());
    }
    Err(format!("cannot write {path}"))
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

#[cfg(test)]
mod tests;
