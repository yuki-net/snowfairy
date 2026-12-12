use super::*;

/// `workspace.targets.exec.start`。
pub(crate) fn wire_start(
    targets: &Targets,
    sessions: &Sessions,
    root: Option<&Path>,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsExecStartRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    if request.program.is_empty() {
        return invalid_request("program is required".to_owned());
    }
    let (route, target_id) = match selected_route(targets, workspace) {
        Ok(selection) => selection,
        Err(()) => return error(sf_protocol::wire::INTERNAL),
    };
    if route == TargetRoute::Local {
        let Some(root) = root else {
            return error(sf_protocol::wire::WORKSPACE_UNAVAILABLE);
        };
        let cwd = match request.cwd.as_deref() {
            Some(cwd) => match resolve_within(root, cwd) {
                Ok(cwd) => cwd,
                Err(message) => return invalid_request(message),
            },
            None => root.to_path_buf(),
        };
        let mut sessions = match sessions.lock() {
            Ok(sessions) => sessions,
            Err(_) => return error(sf_protocol::wire::INTERNAL),
        };
        return match sessions.start_local(&request.program, &request.args, &cwd) {
            Ok(exec_id) => {
                ResponseBody::WorkspaceTargetsExecStart(WorkspaceTargetsExecStartResponse {
                    workspace_id: workspace.clone(),
                    exec_id,
                })
            }
            Err(message) => invalid_request(message),
        };
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    let cwd = request.cwd.clone();
    let mut sessions = match sessions.lock() {
        Ok(sessions) => sessions,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    match sessions.start_remote(&mut router, target_id, request.program, request.args, cwd) {
        Ok(exec_id) => ResponseBody::WorkspaceTargetsExecStart(WorkspaceTargetsExecStartResponse {
            workspace_id: workspace.clone(),
            exec_id,
        }),
        Err(message) => invalid_request(message),
    }
}

/// `workspace.targets.exec.poll`。
pub(crate) fn wire_poll(
    targets: &Targets,
    sessions: &Sessions,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsExecPollRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    let mut sessions = match sessions.lock() {
        Ok(sessions) => sessions,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    match sessions.poll(
        &mut router,
        &request.exec_id,
        request.offset,
        request.max_bytes,
    ) {
        Ok((bytes, next, exited)) => {
            ResponseBody::WorkspaceTargetsExecPoll(WorkspaceTargetsExecPollResponse {
                workspace_id: workspace.clone(),
                exec_id: request.exec_id,
                data_base64: encode_base64(&bytes),
                next,
                exited,
            })
        }
        Err(message) => invalid_request(message),
    }
}

/// `workspace.targets.exec.cancel`。
pub(crate) fn wire_cancel(
    targets: &Targets,
    sessions: &Sessions,
    workspace: &WorkspaceId,
    request: WorkspaceTargetsExecCancelRequest,
) -> ResponseBody {
    if &request.workspace_id != workspace {
        return error(sf_protocol::wire::WORKSPACE_MISMATCH);
    }
    let mut router = match targets.lock() {
        Ok(router) => router,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    let mut sessions = match sessions.lock() {
        Ok(sessions) => sessions,
        Err(_) => return error(sf_protocol::wire::INTERNAL),
    };
    match sessions.cancel(&mut router, &request.exec_id) {
        Ok(()) => ResponseBody::WorkspaceTargetsExecCancel(WorkspaceTargetsExecCancelResponse {
            workspace_id: workspace.clone(),
        }),
        Err(message) => invalid_request(message),
    }
}

fn error(code: &str) -> ResponseBody {
    ResponseBody::Error(sf_protocol::wire::ProtocolError::new(
        sf_protocol::wire::ErrorCode::try_new(code).expect("built-in error code"),
    ))
}

fn invalid_request(message: String) -> ResponseBody {
    ResponseBody::Error(
        sf_protocol::wire::ProtocolError::new(
            sf_protocol::wire::ErrorCode::try_new(sf_protocol::wire::INVALID_REQUEST)
                .expect("built-in error code"),
        )
        .with_detail(message),
    )
}
