use super::*;

use crate::ClientCore;
use bytes::BytesMut;
use futures_util::StreamExt;
use sf_protocol::wire::{
    EventBody, EventEnvelope, SnapshotReason, SnapshotRequest, WorkspaceConnectRequest,
    WorkspaceListRequest,
};
use tokio::time::timeout;

mod restore;

use restore::*;

struct Restored {
    client: QuicClient,
    workspace: WorkspaceId,
    session_id: SessionId,
    /// 再接続後の一括復帰を購読者へ知らせる event。
    recovery: Option<EventEnvelope>,
}

enum RequestOutcome {
    Body(Result<ResponseBody, ConnectionError>),
    /// 送信せずに失敗させ、接続は維持する。
    Failed(ConnectionError),
    Cancelled,
}

/// 再接続待ちの期限と試行回数。
///
/// 期限は切断時に一度だけ決めて保持する。command の処理で反復しても待ち時間を
/// 数え直さない。更新するのは復元の成功と失敗だけ。
#[derive(Default)]
pub(super) struct ReconnectBackoff {
    attempts: u32,
    deadline: Option<tokio::time::Instant>,
}

impl ReconnectBackoff {
    /// 待つべき期限。まだ無ければここで決める。
    pub(super) fn deadline(&mut self) -> tokio::time::Instant {
        *self.deadline.get_or_insert_with(|| {
            tokio::time::Instant::now() + quic::reconnect_delay(self.attempts)
        })
    }

    /// 復元の待機中か。待機中は要求ごとに接続を試みない。
    pub(super) fn waiting(&self) -> bool {
        self.deadline.is_some()
    }

    pub(super) fn succeeded(&mut self) {
        self.attempts = 0;
        self.deadline = None;
    }

    pub(super) fn failed(&mut self) {
        self.attempts = self.attempts.saturating_add(1);
        self.deadline = None;
    }

    /// 再試行を止める（認証拒否・明示的な切断）。
    pub(super) fn suspend(&mut self) {
        self.deadline = None;
    }
}

pub(super) async fn run(
    mut config: QuicConnectionConfig,
    mut commands: tokio::sync::mpsc::Receiver<Command>,
    started: mpsc::SyncSender<Result<WorkspaceId, ConnectionError>>,
    session: Arc<Mutex<Option<SessionId>>>,
) {
    let mut core = ClientCore::default();
    let mut subscribers: Vec<mpsc::SyncSender<EventEnvelope>> = Vec::new();
    let first = match restore(&config, &mut core, &mut subscribers).await {
        Ok(restored) => restored,
        Err(error) => {
            let _ = started.send(Err(error));
            return;
        }
    };
    if let Ok(mut current) = session.lock() {
        *current = Some(first.session_id.clone());
    }
    // 一度解決した Workspace を再接続でも使い、接続中に選択先を変えない。
    config.workspace_id = Some(first.workspace.clone());
    if started.send(Ok(first.workspace.clone())).is_err() {
        first.client.shutdown().await;
        return;
    }
    let mut socket = Some(first.client);
    let mut paused = false;
    let mut backoff = ReconnectBackoff::default();

    loop {
        enum Wait {
            Command(Option<Command>),
            Reconnect,
        }

        let wait = if let Some(client) = socket.as_mut() {
            let (control, bulk) = client.readers();
            tokio::select! {
                command = commands.recv() => Wait::Command(command),
                message = control.next() => {
                    if apply_frame(message, &mut core, &mut subscribers) {
                        continue;
                    }
                    fail_connection(&mut socket, &mut core, &session);
                    continue;
                }
                message = bulk.next() => {
                    if apply_frame(message, &mut core, &mut subscribers) {
                        continue;
                    }
                    fail_connection(&mut socket, &mut core, &session);
                    continue;
                }
            }
        } else if paused {
            Wait::Command(commands.recv().await)
        } else {
            // 再接続の期限は切断時に一度だけ決めて保持する。command を処理しても
            // 数え直さない。数え直すと購読要求が続く限り再接続されない。
            let at = backoff.deadline();
            tokio::select! {
                _ = tokio::time::sleep_until(at) => Wait::Reconnect,
                command = commands.recv() => Wait::Command(command),
            }
        };

        match wait {
            Wait::Reconnect => match restore(&config, &mut core, &mut subscribers).await {
                Ok(restored) => {
                    set_session(&session, &restored.session_id);
                    publish_recovery(&mut subscribers, restored.recovery);
                    socket = Some(restored.client);
                    backoff.succeeded();
                }
                Err(ConnectionError::Rejected(_)) => {
                    // 認証拒否は一時切断ではない。購読者を切断し、再試行しない。
                    clear_session(&session);
                    subscribers.clear();
                    paused = true;
                    backoff.suspend();
                }
                Err(_) => {
                    clear_session(&session);
                    backoff.failed();
                }
            },
            Wait::Command(None) => break,
            Wait::Command(Some(command)) => {
                paused = false;
                match command {
                    Command::Disconnect(reply) => {
                        close(&mut socket).await;
                        core.disconnect();
                        clear_session(&session);
                        paused = true;
                        backoff.suspend();
                        let _ = reply.send(());
                    }
                    Command::Subscribe(reply) => {
                        let (sender, receiver) = mpsc::sync_channel(256);
                        subscribers.push(sender);
                        let _ = reply.send(receiver);
                    }
                    Command::Request(body, deadline, reply) => {
                        // まだ送信していない操作は、待ち手が破棄された後に実行しない。
                        if reply.is_cancelled() {
                            continue;
                        }
                        if std::time::Instant::now() >= deadline {
                            reply.send(Err(ConnectionError::Unavailable));
                            continue;
                        }
                        let result = tokio::time::timeout_at(
                            tokio::time::Instant::from_std(deadline),
                            async {
                                if socket.is_none() {
                                    // 再接続待ちの間は要求ごとに接続を試みない。再試行は
                                    // バックグラウンドの復元だけが担う。
                                    if backoff.waiting() {
                                        return RequestOutcome::Failed(
                                            ConnectionError::Unavailable,
                                        );
                                    }
                                    let restored =
                                        match restore(&config, &mut core, &mut subscribers).await {
                                            Ok(restored) => restored,
                                            Err(error) => {
                                                // 要求経由の失敗もバックオフへ反映する。
                                                backoff.failed();
                                                return RequestOutcome::Body(Err(error));
                                            }
                                        };
                                    set_session(&session, &restored.session_id);
                                    publish_recovery(&mut subscribers, restored.recovery);
                                    socket = Some(restored.client);
                                    backoff.succeeded();
                                }
                                // 復元を待つ間に待ち手が消えた要求は送信しない。
                                if reply.is_cancelled() {
                                    return RequestOutcome::Cancelled;
                                }
                                // 復元を待つ間に期限を過ぎた要求は送らない。Host は実行して
                                // いないため、送信失敗と違って接続も切らない。
                                if std::time::Instant::now() >= deadline {
                                    return RequestOutcome::Failed(ConnectionError::Unavailable);
                                }
                                let body = if let Some(client) = socket.as_mut() {
                                    exchange(client, body, &mut core, &mut subscribers).await
                                } else {
                                    Err(ConnectionError::Unavailable)
                                };
                                RequestOutcome::Body(body)
                            },
                        )
                        .await
                        .unwrap_or(RequestOutcome::Body(Err(ConnectionError::Unavailable)));
                        let result = match result {
                            RequestOutcome::Cancelled => continue,
                            RequestOutcome::Failed(error) => {
                                // 送信していない要求の失敗では接続を閉じない。
                                reply.send(Err(error));
                                continue;
                            }
                            RequestOutcome::Body(result) => result,
                        };
                        if let Err(error) = &result {
                            close(&mut socket).await;
                            core.disconnect();
                            clear_session(&session);
                            if matches!(error, ConnectionError::Rejected(_)) {
                                subscribers.clear();
                                paused = true;
                                backoff.suspend();
                            }
                        }
                        reply.send(result);
                    }
                }
            }
        }
    }
    close(&mut socket).await;
    clear_session(&session);
}
