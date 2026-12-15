//! Client 側で Host と Desktop のプロセス計測結果をまとめる。

use std::sync::Arc;

use sf_protocol::ids::WorkspaceId;
use sf_protocol::process::{
    ProcessConnection, ProcessError, ProcessErrorKind, ProcessOrigin, ProcessRegistry,
    ProcessRootId, ProcessSnapshot,
};

/// Host のレジストリと Desktop のローカル計測を同じ一覧として扱う。
///
/// Remote 接続でも Host 側の値は Host のレジストリから取得し、Desktop 自身の値は
/// このプロセス内で計測したものだけを使う。両者を混ぜて別の Host へ送らない。
pub struct ProcessSession {
    host: Arc<dyn ProcessConnection>,
    local: Option<Arc<dyn ProcessRegistry>>,
    snapshot: ProcessSnapshot,
    /// Host の取得に失敗した理由。直前の Host 一覧を表示している間だけ保持する。
    host_error: Option<String>,
    /// `snapshot` の Host root を取得できた Workspace。別 Workspace の stale を防ぐ。
    host_workspace: Option<WorkspaceId>,
}

impl Clone for ProcessSession {
    fn clone(&self) -> Self {
        Self {
            host: self.host.clone(),
            local: self.local.clone(),
            snapshot: self.snapshot.clone(),
            host_error: self.host_error.clone(),
            host_workspace: self.host_workspace.clone(),
        }
    }
}

impl ProcessSession {
    pub fn new(host: Arc<dyn ProcessConnection>, local: Option<Arc<dyn ProcessRegistry>>) -> Self {
        Self {
            host,
            local,
            snapshot: ProcessSnapshot::default(),
            host_error: None,
            host_workspace: None,
        }
    }

    /// Host へ接続しない target 用。Desktop のローカル計測も持たない。
    pub fn unavailable() -> Self {
        Self::new(Arc::new(UnavailableConnection), None)
    }

    pub fn snapshot(&self) -> &ProcessSnapshot {
        &self.snapshot
    }

    /// Host の一覧が取得できず、直前の値を表示している場合の理由。
    pub fn host_error(&self) -> Option<&str> {
        self.host_error.as_deref()
    }

    /// Host と Desktop の現在値を取得する。失敗時は以前の一覧を保持する。
    pub fn refresh(&mut self, workspace: Option<&WorkspaceId>) -> Result<bool, ProcessError> {
        let mut host_error = None;
        let host = match workspace {
            Some(workspace) => match self.host.snapshot(workspace) {
                Ok(snapshot) => {
                    self.host_workspace = Some(workspace.clone());
                    Some(snapshot)
                }
                // 接続断をプロセス終了と誤認しない。同じ Workspace の直前値だけを stale として保持する。
                Err(error) if self.local.is_some() => {
                    host_error = Some(error.to_string());
                    let same_workspace = self.host_workspace.as_ref() == Some(workspace);
                    Some(ProcessSnapshot {
                        sampled_at_ms: self.snapshot.sampled_at_ms,
                        roots: if same_workspace {
                            self.snapshot
                                .roots_for(ProcessOrigin::Host)
                                .cloned()
                                .collect()
                        } else {
                            Vec::new()
                        },
                    })
                }
                Err(error) => return Err(error),
            },
            None => None,
        };
        let local = self.local.as_ref().map(|local| local.snapshot(None));
        let mut roots = Vec::new();
        let mut sampled_at_ms = 0;
        if let Some(host) = host {
            sampled_at_ms = sampled_at_ms.max(host.sampled_at_ms);
            roots.extend(host.roots);
        }
        if let Some(local) = local {
            sampled_at_ms = sampled_at_ms.max(local.sampled_at_ms);
            roots.extend(local.roots);
        }
        roots.sort_by(|left, right| {
            origin_order(left.origin)
                .cmp(&origin_order(right.origin))
                .then_with(|| kind_order(left.kind).cmp(&kind_order(right.kind)))
                .then_with(|| left.pid.cmp(&right.pid))
        });
        let snapshot = ProcessSnapshot {
            sampled_at_ms,
            roots,
        };
        let changed = snapshot != self.snapshot;
        self.snapshot = snapshot;
        self.host_error = host_error;
        Ok(changed)
    }

    /// 所有元のレジストリにだけ終了を依頼する。
    pub fn terminate(
        &mut self,
        workspace: Option<&WorkspaceId>,
        origin: ProcessOrigin,
        root_id: &ProcessRootId,
    ) -> Result<(), ProcessError> {
        match origin {
            ProcessOrigin::Host => {
                let workspace = workspace.ok_or_else(|| {
                    ProcessError::new(
                        ProcessErrorKind::NotOwned,
                        "Host process is not available without a workspace",
                    )
                })?;
                self.host.terminate(workspace, root_id)
            }
            ProcessOrigin::Desktop => self
                .local
                .as_ref()
                .ok_or_else(|| {
                    ProcessError::new(
                        ProcessErrorKind::NotOwned,
                        "Desktop process registry is unavailable",
                    )
                })?
                .terminate(None, root_id),
        }
    }
}

/// 一覧の並びは wire 契約ではなく表示上の都合。Host の自身 → Workspace の root、
/// Desktop の自身 → ローカル root の順に固定する。
fn origin_order(origin: ProcessOrigin) -> u8 {
    match origin {
        ProcessOrigin::Host => 0,
        ProcessOrigin::Desktop => 1,
    }
}

fn kind_order(kind: sf_protocol::process::ProcessKind) -> u8 {
    use sf_protocol::process::ProcessKind::*;
    match kind {
        Host => 0,
        Desktop => 1,
        Terminal => 2,
        TaskRun => 3,
        Agent => 4,
        Build => 6,
        Git => 7,
        Other => 8,
    }
}

struct UnavailableConnection;

include!("process_connection_tests.rs");
