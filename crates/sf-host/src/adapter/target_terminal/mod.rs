//! 選択中のターゲットへ Terminal を振り分ける `TerminalHost` 実装。
//!
//! `TerminalService` は PTY を [`sf_terminal::adapter::TerminalHost`] port 越しにしか
//! 触らない。その port をこの型で包み、Workspace が v2 拡張のターゲットを選んでいるとき
//! だけ `sf.target.term.*` へ流す。セッション・画面モデル・購読者への配信は既存の
//! `TerminalService` がそのまま持ち、Client から見た操作の意味は変わらない。
//!
//! 拡張側の出力は応答ではなく通知 `sf.target.output` で届く。`read` が呼ばれるたびに
//! 接続を 1 巡させて通知を取り込み、読み取り位置（offset）付きの buffer から返す。
//! buffer が溢れた分は落とし、`lost_before` として「読み取り位置が飛んだ」ことを伝える
//! （`TerminalService` は画面を作り直して配る）。

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use sf_extension_api::v2::{
    RpcNotification,
    target::{
        self, TargetExitedNotification, TargetOutputNotification, TargetStream,
        TargetTermInputParams, TargetTermOpenParams, TargetTermResizeParams,
    },
};
use sf_terminal::adapter::{TerminalHost, process_info, sessions};

use sf_host_extension_runtime::extension_targets::{TargetRoute, TargetRouter};

/// 1 Terminal あたりに保持する出力。超えた分は古いものから落とす。
pub const MAX_BUFFER_BYTES: usize = 1024 * 1024;

/// 出力を 1 つも持たない拡張セッション。
struct OutputBuffer {
    /// 保持している先頭の絶対 offset。ここより前は落ちている。
    start: u64,
    /// これまでに受け取った総 byte 数。末尾の offset。
    total: u64,
    bytes: Vec<u8>,
    /// 終了コード。通知で確定する。
    exit: Option<i32>,
    /// 保持する上限。通常は [`MAX_BUFFER_BYTES`]。
    limit: usize,
}

impl OutputBuffer {
    fn new() -> Self {
        Self::with_limit(MAX_BUFFER_BYTES)
    }

    fn with_limit(limit: usize) -> Self {
        Self {
            start: 0,
            total: 0,
            bytes: Vec::new(),
            exit: None,
            limit,
        }
    }

    fn push(&mut self, data: &[u8]) {
        self.bytes.extend_from_slice(data);
        self.total += data.len() as u64;
        if self.bytes.len() > self.limit {
            let drop = self.bytes.len() - self.limit;
            self.bytes.drain(..drop);
            self.start += drop as u64;
        }
    }

    /// 読み取り位置から最大 `max` byte を返す。`next` は次に読む位置。
    ///
    /// 読み取り位置が保持範囲より前なら、落ちた先頭（`start`）を返して画面を作り直させる。
    /// 位置が末尾より先なら、まだ届いていないものとして空を返す。
    fn read(&mut self, offset: u64, max: u32) -> (Vec<u8>, u64, Option<u64>) {
        let (offset, lost) = if offset < self.start {
            (self.start, Some(self.start))
        } else if offset > self.total {
            (self.total, None)
        } else {
            (offset, None)
        };
        let begin = (offset - self.start) as usize;
        let available = self.bytes.len().saturating_sub(begin);
        let take = available.min(max as usize);
        let bytes = self.bytes[begin..begin + take].to_vec();
        (bytes, offset + take as u64, lost)
    }
}

struct RemoteSession {
    target_id: String,
    /// 拡張が発行した Terminal の ID。
    terminal_id: String,
    buffer: OutputBuffer,
}

/// ローカル実行と v2 拡張のターゲットを振り分ける `TerminalHost`。
pub struct TargetTerminalHost {
    local: Box<dyn TerminalHost + Send + Sync>,
    router: Arc<Mutex<TargetRouter>>,
    sessions: Mutex<BTreeMap<String, RemoteSession>>,
}

impl TargetTerminalHost {
    pub fn new<H>(local: H, router: Arc<Mutex<TargetRouter>>) -> Self
    where
        H: TerminalHost + Send + Sync + 'static,
    {
        Self {
            local: Box::new(local),
            router,
            sessions: Mutex::new(BTreeMap::new()),
        }
    }

    /// この Terminal が拡張側にあるなら、その提供元と拡張側 ID。
    fn remote(&self, id: &str) -> Option<(String, String)> {
        self.sessions
            .lock()
            .ok()?
            .get(id)
            .map(|session| (session.target_id.clone(), session.terminal_id.clone()))
    }

    /// `id` が拡張側なら `next` を実行する。ローカル側なら `None` を返す。
    fn with_remote<T>(
        &self,
        id: &str,
        next: impl FnOnce(&mut RemoteSession) -> Result<T, String>,
    ) -> Option<Result<T, String>> {
        let mut sessions = match self.sessions.lock() {
            Ok(sessions) => sessions,
            Err(_) => return Some(Err("terminal buffer is unavailable".into())),
        };
        sessions.get_mut(id).map(next)
    }

    fn router<T>(
        &self,
        use_it: impl FnOnce(&mut TargetRouter) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut router = self
            .router
            .lock()
            .map_err(|_| "target router is unavailable".to_owned())?;
        use_it(&mut router)
    }

    /// Workspace の選択から実行先を決める。`Local` ならローカルの PTY を使う。
    fn route_for(&self, workspace: &str) -> Result<(TargetRoute, String), String> {
        self.router(|router| {
            let selected = router.selected(workspace).to_owned();
            Ok((router.route(workspace), selected))
        })
    }
}

impl TerminalHost for TargetTerminalHost {
    fn information(&self) -> Result<process_info::Information, String> {
        // profile と既定 shell は Host のローカル判断。ターゲットは自分の shell を持つ。
        self.local.information()
    }

    fn spawn(&self, request: &sessions::SpawnRequest) -> Result<String, String> {
        let (route, target_id) = self.route_for(&request.workspace)?;
        if route == TargetRoute::Local {
            return self.local.spawn(request);
        }
        let terminal_id = self.router(|router| {
            router.term_open(TargetTermOpenParams {
                target_id: target_id.clone(),
                // 拡張のターゲットは自分のファイルシステム根を持つため、Host の絶対 path は
                // 渡さない（契約の path はターゲット root 相対）。
                cwd: None,
                columns: request.initial_size.columns,
                rows: request.initial_size.rows,
            })
        })?;
        let id = session_id(&target_id, &terminal_id);
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "terminal buffer is unavailable".to_owned())?;
        sessions.insert(
            id.clone(),
            RemoteSession {
                target_id,
                terminal_id,
                buffer: OutputBuffer::new(),
            },
        );
        Ok(id)
    }

    fn attach(&self, id: &str) -> Result<(), String> {
        if self.remote(id).is_some() {
            // 拡張側の PTY は open の時点で購読が始まっている。
            return Ok(());
        }
        self.local.attach(id)
    }

    fn detach(&self, id: &str) -> Result<(), String> {
        if self.remote(id).is_some() {
            return Ok(());
        }
        self.local.detach(id)
    }

    fn write(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let Some((target_id, terminal_id)) = self.remote(id) else {
            return self.local.write(id, bytes);
        };
        // 契約の `data` は文字列。端末入力は UTF-8 を前提にする。
        let data = String::from_utf8_lossy(bytes).into_owned();
        self.router(|router| {
            router.term_input(TargetTermInputParams {
                target_id,
                terminal_id,
                data,
            })
        })
    }

    fn resize(&self, id: &str, size: sessions::Size) -> Result<(), String> {
        let Some((target_id, terminal_id)) = self.remote(id) else {
            return self.local.resize(id, size);
        };
        self.router(|router| {
            router.term_resize(TargetTermResizeParams {
                target_id,
                terminal_id,
                columns: size.columns,
                rows: size.rows,
            })
        })
    }

    fn read(
        &self,
        id: &str,
        offset: u64,
        max_bytes: u32,
        timeout_ms: u32,
    ) -> Result<sessions::Output, String> {
        let Some((target_id, _)) = self.remote(id) else {
            return self.local.read(id, offset, max_bytes, timeout_ms);
        };
        // 待っている間に届いた通知を取り込む。無ければ timeout まで待って空を返す。
        let notifications = self.router(|router| {
            router.drain_notifications(&target_id, Duration::from_millis(timeout_ms as u64))
        })?;
        let mut result = None;
        self.with_remote(id, |session| {
            for notification in &notifications {
                apply_notification(session, notification);
            }
            let (bytes, next, lost_before) = session.buffer.read(offset, max_bytes);
            let exit = session
                .buffer
                .exit
                .map(|code| sessions::ExitStatus { code: Some(code) });
            result = Some(sessions::Output {
                bytes,
                next,
                lost_before,
                exit,
                read_error: None,
                write_error: None,
            });
            Ok(())
        })
        .transpose()?;
        result.ok_or_else(|| "terminal session is not tracked".to_owned())
    }

    fn kill(&self, id: &str) -> Result<(), String> {
        let Some((target_id, terminal_id)) = self.remote(id) else {
            return self.local.kill(id);
        };
        self.router(|router| router.term_close(&target_id, &terminal_id))
    }

    fn forget(&self, id: &str) -> Result<(), String> {
        let removed = self
            .sessions
            .lock()
            .map(|mut sessions| sessions.remove(id).is_some())
            .map_err(|_| "terminal buffer is unavailable".to_owned())?;
        if removed {
            return Ok(());
        }
        self.local.forget(id)
    }
}

/// 通知をセッションの buffer へ反映する。他の Terminal・他の Target の通知は無視する。
fn apply_notification(session: &mut RemoteSession, notification: &RpcNotification) {
    let Some(params) = notification.params.as_ref() else {
        return;
    };
    match notification.method.as_str() {
        target::OUTPUT_NOTIFICATION => {
            let Ok(output) = serde_json::from_value::<TargetOutputNotification>(params.clone())
            else {
                return;
            };
            if !matches_target(&output.target_id, &output.stream, session) {
                return;
            }
            session.buffer.push(output.data.as_bytes());
        }
        target::EXITED_NOTIFICATION => {
            let Ok(exited) = serde_json::from_value::<TargetExitedNotification>(params.clone())
            else {
                return;
            };
            if !matches_target(&exited.target_id, &exited.stream, session) {
                return;
            }
            session.buffer.exit = Some(exited.code);
        }
        _ => {}
    }
}

fn matches_target(target_id: &str, stream: &TargetStream, session: &RemoteSession) -> bool {
    if target_id != session.target_id {
        return false;
    }
    match stream {
        TargetStream::Terminal { terminal_id } => *terminal_id == session.terminal_id,
        TargetStream::Exec { .. } => false,
    }
}

/// 拡張側の Terminal を Host のセッション ID へ写す。
fn session_id(target_id: &str, terminal_id: &str) -> String {
    format!("target:{target_id}:{terminal_id}")
}

#[cfg(test)]
mod tests;
