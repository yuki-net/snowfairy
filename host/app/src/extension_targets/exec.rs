//! 選択中ターゲットでのコマンド実行（`workspace.targets.exec.*`）の振り分け。
//!
//! Terminal と同じ規則で実行先を決める。拡張側は `sf.target.exec.*` へ流し、
//! ローカル実行は Host が子プロセスを直接持つ。どちらも読み取り位置（offset）付きの
//! buffer に出力を溜め、`poll` で切り出す。終了の回収は `cancel` が兼ねる。

use std::{
    collections::BTreeMap,
    io::Read,
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use sf_extension_api::v2::target::{
    self, TargetExecStartParams, TargetExitedNotification, TargetOutputNotification, TargetStream,
};
use sf_protocol::wire::{
    ResponseBody, WorkspaceId, WorkspaceTargetsExecCancelRequest,
    WorkspaceTargetsExecCancelResponse, WorkspaceTargetsExecPollRequest,
    WorkspaceTargetsExecPollResponse, WorkspaceTargetsExecStartRequest,
    WorkspaceTargetsExecStartResponse,
};

use super::{TargetRoute, TargetRouter, ops::selected_route};

/// 出力 buffer の上限。Terminal の [`super::terminal::MAX_BUFFER_BYTES`] と揃える。
pub const MAX_EXEC_BYTES: usize = 1024 * 1024;
/// 拡張の通知を取りに行く待ち時間。`poll` は待たずに手持ちを返す。
const DRAIN_TIMEOUT: Duration = Duration::from_millis(0);

/// Host が採番する実行 ID。ローカル・拡張どちらの実行も同じ名前空間で扱い、
// 拡張が返す ID の衝突を Host 側で吸収する。
fn exec_id(next: u64) -> String {
    format!("x{next}")
}

/// offset 付きの出力保持。Terminal の buffer と同じ規則（上限を超えた分は古いものから落とす）。
struct OutputBuffer {
    start: u64,
    total: u64,
    bytes: Vec<u8>,
    exited: Option<i32>,
}

impl OutputBuffer {
    fn new() -> Self {
        Self {
            start: 0,
            total: 0,
            bytes: Vec::new(),
            exited: None,
        }
    }

    fn push(&mut self, data: &[u8]) {
        self.bytes.extend_from_slice(data);
        self.total += data.len() as u64;
        if self.bytes.len() > MAX_EXEC_BYTES {
            let drop = self.bytes.len() - MAX_EXEC_BYTES;
            self.bytes.drain(..drop);
            self.start += drop as u64;
        }
    }

    fn read(&self, offset: u64, max: u32) -> (Vec<u8>, u64) {
        let offset = offset.clamp(self.start, self.total);
        let begin = (offset - self.start) as usize;
        let take = self.bytes.len().saturating_sub(begin).min(max as usize);
        (
            self.bytes[begin..begin + take].to_vec(),
            offset + take as u64,
        )
    }
}

struct LocalExec {
    child: Child,
    buffer: Arc<Mutex<OutputBuffer>>,
}

struct RemoteExec {
    target_id: String,
    exec_id: String,
    buffer: OutputBuffer,
}

/// コマンド実行の対応表。`poll` の読み取り位置はここが保持する。
pub struct ExecSessions {
    next: u64,
    local: BTreeMap<String, LocalExec>,
    remote: BTreeMap<String, RemoteExec>,
}

impl ExecSessions {
    pub fn new() -> Self {
        Self {
            next: 1,
            local: BTreeMap::new(),
            remote: BTreeMap::new(),
        }
    }

    fn assign(&mut self) -> String {
        let id = exec_id(self.next);
        self.next += 1;
        id
    }

    /// 実行を開始する。`cwd` は呼び出し側が Workspace root 内に解決した絶対 path。
    pub fn start_local(
        &mut self,
        program: &str,
        args: &[String],
        cwd: &Path,
    ) -> Result<String, String> {
        if program.is_empty() {
            return Err("program is required".to_owned());
        }
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("cannot start {program}: {error}"))?;
        let buffer = Arc::new(Mutex::new(OutputBuffer::new()));
        if let Some(stdout) = child.stdout.take() {
            spawn_reader(stdout, Arc::clone(&buffer));
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_reader(stderr, Arc::clone(&buffer));
        }
        let id = self.assign();
        self.local.insert(id.clone(), LocalExec { child, buffer });
        Ok(id)
    }

    pub fn start_remote(
        &mut self,
        router: &mut TargetRouter,
        target_id: String,
        program: String,
        args: Vec<String>,
        cwd: Option<String>,
    ) -> Result<String, String> {
        let exec_id = router.exec_start(TargetExecStartParams {
            target_id: target_id.clone(),
            program,
            args,
            cwd,
        })?;
        let id = self.assign();
        self.remote.insert(
            id.clone(),
            RemoteExec {
                target_id,
                exec_id,
                buffer: OutputBuffer::new(),
            },
        );
        Ok(id)
    }

    /// 出力を切り出す。`next` が次の読み取り位置。`exited` が入っていれば終了している。
    pub fn poll(
        &mut self,
        router: &mut TargetRouter,
        exec_id: &str,
        offset: u64,
        max_bytes: u32,
    ) -> Result<(Vec<u8>, u64, Option<i32>), String> {
        if let Some(session) = self.remote.get_mut(exec_id) {
            let notifications = router
                .drain_notifications(&session.target_id.clone(), DRAIN_TIMEOUT)
                .unwrap_or_default();
            for notification in &notifications {
                apply_notification(session, notification);
            }
            let (bytes, next) = session.buffer.read(offset, max_bytes);
            return Ok((bytes, next, session.buffer.exited));
        }
        let Some(session) = self.local.get_mut(exec_id) else {
            return Err(format!("unknown exec {exec_id}"));
        };
        match session.child.try_wait() {
            Ok(Some(status)) => {
                if let Ok(mut buffer) = session.buffer.lock() {
                    buffer.exited = status.code();
                }
            }
            Ok(None) => {}
            Err(error) => return Err(format!("cannot poll {exec_id}: {error}")),
        }
        let buffer = session
            .buffer
            .lock()
            .map_err(|_| "exec buffer is unavailable".to_owned())?;
        let (bytes, next) = buffer.read(offset, max_bytes);
        Ok((bytes, next, buffer.exited))
    }

    /// 実行を取り消し、対応を破棄する。終了済みの回収も兼ねる。
    pub fn cancel(&mut self, router: &mut TargetRouter, exec_id: &str) -> Result<(), String> {
        if let Some(session) = self.remote.remove(exec_id) {
            // 拡張側の取り消しに失敗しても、Host 側の対応は破棄する。
            let _ = router.exec_cancel(&session.target_id, &session.exec_id);
            return Ok(());
        }
        let Some(mut session) = self.local.remove(exec_id) else {
            return Err(format!("unknown exec {exec_id}"));
        };
        let _ = session.child.kill();
        let _ = session.child.wait();
        Ok(())
    }
}

impl Drop for ExecSessions {
    fn drop(&mut self) {
        // 残った子プロセスは置いていかずに落とす。
        for (_, mut session) in std::mem::take(&mut self.local) {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
    }
}

fn spawn_reader(stream: impl Read + Send + 'static, buffer: Arc<Mutex<OutputBuffer>>) {
    std::thread::spawn(move || {
        let mut stream = stream;
        let mut chunk = [0u8; 8192];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    if let Ok(mut buffer) = buffer.lock() {
                        buffer.push(&chunk[..read]);
                    }
                }
                Err(_) => break,
            }
        }
    });
}

fn apply_notification(
    session: &mut RemoteExec,
    notification: &sf_extension_api::v2::RpcNotification,
) {
    let Some(params) = notification.params.as_ref() else {
        return;
    };
    match notification.method.as_str() {
        target::OUTPUT_NOTIFICATION => {
            let Ok(output) = serde_json::from_value::<TargetOutputNotification>(params.clone())
            else {
                return;
            };
            if output.target_id != session.target_id {
                return;
            }
            if !matches!(output.stream, TargetStream::Exec { ref exec_id } if exec_id == &session.exec_id)
            {
                return;
            }
            session.buffer.push(output.data.as_bytes());
        }
        target::EXITED_NOTIFICATION => {
            let Ok(exited) = serde_json::from_value::<TargetExitedNotification>(params.clone())
            else {
                return;
            };
            if exited.target_id != session.target_id {
                return;
            }
            if !matches!(exited.stream, TargetStream::Exec { ref exec_id } if exec_id == &session.exec_id)
            {
                return;
            }
            session.buffer.exited = Some(exited.code);
        }
        _ => {}
    }
}

/// Workspace root 内の相対 path を絶対 path へ解決する。外への脱出は拒否する。
pub fn resolve_within(root: &Path, raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() {
        return Err("path is required".to_owned());
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err("path must be relative to the target root".to_owned());
    }
    let mut collected = PathBuf::from(root);
    for component in path.components() {
        match component {
            Component::Normal(part) => collected.push(part),
            Component::CurDir => {}
            _ => return Err("path must stay inside the target root".to_owned()),
        }
    }
    Ok(collected)
}

/// base64 の decode。契約の `bytesBase64` は標準 alphabet。
pub fn decode_base64(raw: &str) -> Result<Vec<u8>, String> {
    BASE64
        .decode(raw)
        .map_err(|_| "bytesBase64 is not valid base64".to_owned())
}

/// base64 の encode。
pub fn encode_base64(bytes: &[u8]) -> String {
    BASE64.encode(bytes)
}

type Targets = Arc<Mutex<TargetRouter>>;
type Sessions = Arc<Mutex<ExecSessions>>;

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

#[cfg(test)]
mod tests;
