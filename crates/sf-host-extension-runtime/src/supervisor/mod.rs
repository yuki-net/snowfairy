//! 拡張ホストの子プロセスを監督する。Host の起動時に確定した bytes を再起動時も使用する。

use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::{
    InvocationContext, MAX_DISPATCH_BYTES, RELEASE_CLAIMS_OPERATION, Response,
    SESSION_DETACHED_OPERATION,
};

use worker::Worker;

const RESPONSE_LIMIT: u64 = 512 * 1024;
pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) const POLL: Duration = Duration::from_millis(100);
pub(super) const TERMINATION_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_PENDING_DISCONNECTS: usize = 1024;
/// 監視通知の滞留上限。超えた分は古いものから捨てる。
pub const MAX_PENDING_WATCH_EVENTS: usize = 1024;
/// 1 回の監督 loop で送る監視通知の上限。
pub(super) const MAX_WATCH_EVENTS_PER_POLL: usize = 64;
pub(super) const WATCH_EVENT_TIMEOUT: Duration = Duration::from_secs(5);

/// Host → 拡張の監視通知の送信 queue。(extension id, payload)。
/// supervisor の監督スレッドが受け取り、購読中の拡張へ dispatch する。
pub type WatchEventQueue = Arc<Mutex<VecDeque<(String, String)>>>;

/// 共有する監視通知 queue を作る。
pub fn watch_event_queue() -> WatchEventQueue {
    Arc::new(Mutex::new(VecDeque::new()))
}

/// 監視通知を queue へ積む。上限を超えた分は古いものから捨てる。
///
/// 形式の不正な通知は積まない。
pub fn push_watch_event(queue: &WatchEventQueue, extension: &str, payload: String) {
    if extension.is_empty() || extension.len() > 128 || payload.len() > MAX_DISPATCH_BYTES {
        return;
    }
    if let Ok(mut queue) = queue.lock() {
        if queue.len() >= MAX_PENDING_WATCH_EVENTS {
            queue.pop_front();
        }
        queue.push_back((extension.to_owned(), payload));
    }
}

#[cfg(test)]
mod watch_event_tests {
    use super::*;

    #[test]
    fn watch_event_queue_is_bounded_and_rejects_invalid_entries() {
        let queue = watch_event_queue();
        push_watch_event(&queue, "dev.example.git", "{}".into());
        assert_eq!(queue.lock().unwrap().len(), 1);
        push_watch_event(&queue, "", "{}".into());
        push_watch_event(
            &queue,
            "dev.example.git",
            "x".repeat(MAX_DISPATCH_BYTES + 1),
        );
        assert_eq!(queue.lock().unwrap().len(), 1, "不正な通知は積まない");
        for _ in 0..(MAX_PENDING_WATCH_EVENTS + 8) {
            push_watch_event(&queue, "dev.example.git", "{}".into());
        }
        let guard = queue.lock().unwrap();
        assert_eq!(guard.len(), MAX_PENDING_WATCH_EVENTS);
        assert_eq!(guard.front().unwrap().0, "dev.example.git");
    }
}

#[derive(Default)]
struct Disconnects {
    pending: VecDeque<InvocationContext>,
    release_all: bool,
}

impl Disconnects {
    fn push(&mut self, context: InvocationContext) {
        if self.pending.len() >= MAX_PENDING_DISCONNECTS {
            self.pending.clear();
            self.release_all = true;
        } else if !self.release_all {
            self.pending.push_back(context);
        }
    }

    fn pop(&mut self) -> Option<(&'static str, InvocationContext)> {
        if std::mem::take(&mut self.release_all) {
            Some((
                RELEASE_CLAIMS_OPERATION,
                InvocationContext {
                    session: "host-internal".into(),
                    workspace: "host".into(),
                },
            ))
        } else {
            self.pending
                .pop_front()
                .map(|context| (SESSION_DETACHED_OPERATION, context))
        }
    }
}

#[cfg(test)]
mod disconnect_tests {
    use super::*;

    #[test]
    fn overflow_coalesces_and_bounds_disconnects() {
        let context = InvocationContext {
            session: "session".into(),
            workspace: "workspace".into(),
        };
        let mut events = Disconnects::default();
        events.push(context.clone());
        let (operation, delivered) = events.pop().unwrap();
        assert_eq!(operation, SESSION_DETACHED_OPERATION);
        assert_eq!(delivered.session, context.session);
        for _ in 0..MAX_PENDING_DISCONNECTS + 10 {
            events.push(context.clone());
        }
        assert!(events.pending.is_empty());
        assert_eq!(events.pop().unwrap().0, RELEASE_CLAIMS_OPERATION);
        assert!(events.pop().is_none());
        events.push(context);
        assert_eq!(events.pop().unwrap().0, SESSION_DETACHED_OPERATION);
    }
}

struct Dispatch {
    id: String,
    operation: String,
    payload: String,
    context: InvocationContext,
    abandoned: Arc<AtomicBool>,
    reply: mpsc::Sender<Result<String, String>>,
}

/// Host 側で検証済みの capability を処理する。未対応の操作は拒否する。
pub trait HostCallHandler: Send + Sync {
    fn call(
        &self,
        extension: &str,
        method: &str,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, String>;
    /// dispatch 中の能力呼び出しに Host が認証した接続情報を付与する。
    fn call_in_context(
        &self,
        extension: &str,
        method: &str,
        payload: serde_json::Value,
        _context: Option<&InvocationContext>,
    ) -> Result<serde_json::Value, String> {
        self.call(extension, method, payload)
    }
    fn release(&self, _extension: Option<&str>) {}
}

/// 署名と互換性を呼び出し側で確認した component の起動時スナップショット。
#[derive(Clone, Debug)]
pub struct ComponentImage {
    pub id: String,
    pub bytes: Vec<u8>,
    pub require_dispatch: bool,
}

#[derive(Clone)]
struct RuntimeImage {
    image: ComponentImage,
    native: bool,
}

/// 現在動いているものと、次回起動時の設定を混同しないための実行状態。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SupervisorStatus {
    Starting,
    Running {
        pid: u32,
        active: Vec<String>,
        failed: BTreeMap<String, String>,
    },
    Stopped {
        reason: String,
    },
}

pub struct ExtensionSupervisor {
    stop: mpsc::Sender<()>,
    calls: mpsc::SyncSender<Dispatch>,
    cancelled: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    status: Arc<Mutex<SupervisorStatus>>,
    disconnects: Arc<Mutex<Disconnects>>,
    watch_events: WatchEventQueue,
}

/// 実行ファイルの存在だけで能力を宣言せず、別プロセスと版を照合する。
pub fn probe_worker(executable: &Path) -> Result<Response, String> {
    let mut worker = Worker::spawn(executable)?;
    let result = worker.handshake(None);
    worker.shutdown(None);
    result
}

impl Drop for ExtensionSupervisor {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        let _ = self.stop.send(());
        // 監督スレッドの再起動・応答は時間制限付き。終了処理中も必ず子を回収する。
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn update(status: &Mutex<SupervisorStatus>, value: SupervisorStatus) {
    if let Ok(mut status) = status.lock() {
        *status = value;
    }
}

mod api;
mod run;
mod worker;

use run::supervise;
