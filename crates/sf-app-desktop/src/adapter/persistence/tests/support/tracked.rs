use std::path::Path;
use std::sync::{Arc, Mutex};

use sf_app_core::client_state::WorkbenchWatch;
use sf_protocol::ids::WorkspaceId;
use sf_protocol::workbench::{ConversationViewState, VersionedViewState};

use crate::adapter::persistence::{HostConversationRepository, LocalConversationRepository};

use super::SharedSubscription;

/// Workspace ごとの呼び出しを記録する fake 接続。Workspace を持たない間の
/// no-op と、切替・閉鎖後の購読 thread の停止を確認する。
pub(crate) struct TrackedWorkbench {
    state: Mutex<TrackedState>,
    subscribe_signal: std::sync::mpsc::Sender<WorkspaceId>,
    subscribe_receiver: Mutex<std::sync::mpsc::Receiver<WorkspaceId>>,
}

#[derive(Default)]
pub(crate) struct TrackedState {
    views: std::collections::HashMap<WorkspaceId, VersionedViewState>,
    pub(crate) calls: Vec<TrackedCall>,
    subscribers: std::collections::HashMap<WorkspaceId, Vec<std::sync::mpsc::Sender<u64>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TrackedCall {
    Get(WorkspaceId),
    Update(WorkspaceId),
    Subscribe(WorkspaceId),
}

impl TrackedWorkbench {
    pub(crate) fn new() -> Self {
        let (signal, receiver) = std::sync::mpsc::channel();
        Self {
            state: Mutex::new(TrackedState::default()),
            subscribe_signal: signal,
            subscribe_receiver: Mutex::new(receiver),
        }
    }

    pub(crate) fn calls(&self) -> Vec<TrackedCall> {
        self.state.lock().unwrap().calls.clone()
    }

    pub(crate) fn count(&self, predicate: impl Fn(&TrackedCall) -> bool) -> usize {
        self.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|call| predicate(call))
            .count()
    }

    /// 条件が満たされるまで待つ。購読 thread の初回取り込み完了の確認に使う。
    pub(crate) fn wait_for(&self, predicate: impl Fn(&TrackedState) -> bool) -> bool {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if predicate(&self.state.lock().unwrap()) {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// 指定した Workspace の購読が始まるまで待つ。
    pub(crate) fn wait_subscribe(&self, workspace: &WorkspaceId) -> bool {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return false;
            }
            match self
                .subscribe_receiver
                .lock()
                .unwrap()
                .recv_timeout(remaining)
            {
                Ok(found) if &found == workspace => return true,
                Ok(_) => continue,
                Err(_) => return false,
            }
        }
    }

    /// 別 Client として Workspace を直接更新し、購読者へ通知する。
    pub(crate) fn update_remote(&self, workspace: &WorkspaceId, view: ConversationViewState) {
        let revision = {
            let mut state = self.state.lock().unwrap();
            let entry = state.views.entry(workspace.clone()).or_default();
            let expected = entry.revision;
            entry.update(expected, view).unwrap();
            entry.revision
        };
        if let Some(subscribers) = self.state.lock().unwrap().subscribers.get_mut(workspace) {
            subscribers.retain(|sender| sender.send(revision).is_ok());
        }
    }
}

impl sf_protocol::workbench::WorkbenchConnection for TrackedWorkbench {
    fn get(&self, workspace: &WorkspaceId) -> Result<VersionedViewState, String> {
        let mut state = self.state.lock().unwrap();
        state.calls.push(TrackedCall::Get(workspace.clone()));
        Ok(state.views.get(workspace).cloned().unwrap_or_default())
    }

    fn update(
        &self,
        workspace: &WorkspaceId,
        expected: u64,
        view: ConversationViewState,
    ) -> Result<sf_protocol::workbench::WorkbenchUpdate, String> {
        let mut state = self.state.lock().unwrap();
        state.calls.push(TrackedCall::Update(workspace.clone()));
        let (snapshot, updated) = {
            let entry = state.views.entry(workspace.clone()).or_default();
            match entry.update(expected, view) {
                Ok(_) => (entry.clone(), true),
                Err(sf_protocol::workbench::ViewUpdateError::Conflict { .. }) => {
                    (entry.clone(), false)
                }
                Err(_) => return Err("overflow".into()),
            }
        };
        if updated && let Some(subscribers) = state.subscribers.get_mut(workspace) {
            subscribers.retain(|sender| sender.send(snapshot.revision).is_ok());
        }
        Ok(if updated {
            sf_protocol::workbench::WorkbenchUpdate::Updated(snapshot)
        } else {
            sf_protocol::workbench::WorkbenchUpdate::Conflict(snapshot)
        })
    }

    fn subscribe(
        &self,
        workspace: &WorkspaceId,
    ) -> Result<Box<dyn sf_protocol::workbench::WorkbenchSubscription>, String> {
        let (sender, receiver) = std::sync::mpsc::channel();
        {
            let mut state = self.state.lock().unwrap();
            state.calls.push(TrackedCall::Subscribe(workspace.clone()));
            state
                .subscribers
                .entry(workspace.clone())
                .or_default()
                .push(sender);
        }
        let _ = self.subscribe_signal.send(workspace.clone());
        Ok(Box::new(SharedSubscription(receiver)))
    }
}

pub(crate) fn tracked_repository(
    directory: &Path,
    workbench: &Arc<TrackedWorkbench>,
    watch: &WorkbenchWatch,
) -> (HostConversationRepository, Arc<LocalConversationRepository>) {
    let local = Arc::new(LocalConversationRepository::new(
        directory.join("conversations.json"),
    ));
    let repository =
        HostConversationRepository::new(local.clone(), workbench.clone(), watch.clone());
    (repository, local)
}
