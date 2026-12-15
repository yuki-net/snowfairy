//! Desktop / Web で異なる同期通知の受け口を集約する port。
//!
//! 変更通知は `SyncNotifications` が `SyncEvent` の列として UI へ届ける。Desktop は
//! watch の blocking 受信を背景 thread に移し、Web は接続の event pump から届く
//! unbounded stream をそのまま使う。送信側（購読開始・解除・公開・復元）の platform 差は
//! `SessionViewHandle` が内側に吸収し、UI は cfg 無しで同じコードを呼ぶ。

use std::pin::Pin;

use futures_channel::mpsc as channel;
use futures_util::stream::{Stream, StreamExt};

#[cfg(not(target_arch = "wasm32"))]
use crate::client_state::SessionViewSync;
use crate::client_state::{SessionViewWatch, WorkbenchWatch, WorkspaceViewState};
use sf_protocol::ids::WorkspaceId;

/// 同期元の種類。UI は種類ごとに決まった適用処理を呼ぶ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncEvent {
    /// 他 Client が共有したタブ構成。
    SessionView,
    /// 他 Client が保存した Workbench。
    Workbench,
    /// Host の文書が変わった（Web のみ届く）。
    Documents,
}

/// 共有状態の変更通知を UI へ届ける port。
///
/// Desktop は watch ごとに背景 thread を spawning して blocking 受信し、届いた通知を
/// async channel へ転送する。Web は event pump の unbounded stream を `select_all` で
/// 1つにまとめる。どちらも通知順は元の経路の順序を保つ。
pub struct SyncNotifications {
    events: Pin<Box<dyn Stream<Item = SyncEvent> + Send>>,
}

impl SyncNotifications {
    /// 利用可能な通知源から port を作る。どの通知源も無い場合は `None`。
    ///
    /// `session_view` / `workbench` は有効かどうかの判定に使い、受信経路は platform ごとに
    /// 内側で選ぶ。
    pub fn new(
        session_view: Option<&SessionViewHandle>,
        workbench: Option<WorkbenchWatch>,
    ) -> Option<Self> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::from_watches(session_view.map(|handle| handle.watch().clone()), workbench)
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::web(session_view.is_some(), workbench.is_some())
        }
    }

    /// 次の通知を待つ。通知源が全て閉じたら `None`。
    pub async fn next(&mut self) -> Option<SyncEvent> {
        self.events.next().await
    }

    /// Desktop: watch の blocking 受信を背景 thread に移し、async channel へ転送する。
    #[cfg(not(target_arch = "wasm32"))]
    fn from_watches(
        session_view: Option<SessionViewWatch>,
        workbench: Option<WorkbenchWatch>,
    ) -> Option<Self> {
        let (sender, receiver) = channel::unbounded();
        let mut sources = 0;
        if let Some(watch) = session_view {
            // 購読は port を作るスレッドで張る。thread を待つ間の通知も取りこぼさない。
            forward_blocking(watch.subscribe(), SyncEvent::SessionView, sender.clone());
            sources += 1;
        }
        if let Some(watch) = workbench {
            forward_blocking(watch.subscribe(), SyncEvent::Workbench, sender.clone());
            sources += 1;
        }
        (sources > 0).then(|| Self {
            events: Box::pin(receiver),
        })
    }

    /// Web: event pump の unbounded stream を1つにまとめる。
    #[cfg(target_arch = "wasm32")]
    fn web(session_view: bool, workbench: bool) -> Option<Self> {
        let session_view = session_view
            .then(crate::client_state::web_host::session_view_changes)
            .flatten();
        let workbench = workbench
            .then(crate::client_state::web_host::workbench_changes)
            .flatten();
        let documents = crate::client_state::web_host::document_changes();
        merge_streams(session_view, workbench, documents).map(|events| Self { events })
    }
}

/// blocking 受信済みの receiver を背景 thread へ移し、通知を async channel へ転送する。
///
/// 購読は port を作るスレッドで張済みなので、届いた通知は全て転送される。UI 側は
/// `next` で受け、取りこぼしの有無は watch の sequence / revision で判定する。
#[cfg(not(target_arch = "wasm32"))]
fn forward_blocking(
    receiver: std::sync::mpsc::Receiver<u64>,
    event: SyncEvent,
    sender: channel::UnboundedSender<SyncEvent>,
) {
    std::thread::Builder::new()
        .name("snowfairy-sync-notify".to_owned())
        .spawn(move || {
            while receiver.recv().is_ok() {
                if sender.unbounded_send(event).is_err() {
                    return;
                }
            }
        })
        .expect("同期通知の転送 thread を起動できません");
}

/// 複数の unbounded stream を1つの `SyncEvent` 列にまとめる。Web の受信経路の実体で、
/// test では native からも検証する。
#[cfg(any(target_arch = "wasm32", test))]
fn merge_streams(
    session_view: Option<channel::UnboundedReceiver<()>>,
    workbench: Option<channel::UnboundedReceiver<()>>,
    documents: Option<channel::UnboundedReceiver<()>>,
) -> Option<Pin<Box<dyn Stream<Item = SyncEvent> + Send>>> {
    let mut streams: Vec<Pin<Box<dyn Stream<Item = SyncEvent> + Send>>> = Vec::new();
    if let Some(receiver) = session_view {
        streams.push(Box::pin(receiver.map(|_| SyncEvent::SessionView)));
    }
    if let Some(receiver) = workbench {
        streams.push(Box::pin(receiver.map(|_| SyncEvent::Workbench)));
    }
    if let Some(receiver) = documents {
        streams.push(Box::pin(receiver.map(|_| SyncEvent::Documents)));
    }
    if streams.is_empty() {
        return None;
    }
    Some(Box::pin(futures_util::stream::select_all(streams)))
}

/// Workspace の view state 共有のハンドル。platform の差はこの内側に閉じる。
#[derive(Clone)]
pub struct SessionViewHandle {
    inner: SessionViewHandleInner,
}

#[derive(Clone)]
enum SessionViewHandleInner {
    #[cfg(not(target_arch = "wasm32"))]
    Native(std::sync::Arc<SessionViewSync>),
    #[cfg(target_arch = "wasm32")]
    Web(SessionViewWatch),
}

include!("session_view_handle.rs");
