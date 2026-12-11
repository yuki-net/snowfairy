use std::{path::Path, sync::Mutex};

use sf_protocol::editor_core::{ConversationId, DocumentId, WorkspaceId};
use sf_protocol::workbench::{VersionedViewState, ZoneLayoutViewState};
use sf_workspace::client_state::{
    ConversationRecord, ConversationViewState, WorkbenchWatch, WorkspaceViewState,
};

mod tracked;

pub(super) use tracked::*;

pub(super) struct SharedWorkbench {
    pub(super) state: Mutex<VersionedViewState>,
    pub(super) subscribers: Mutex<Vec<std::sync::mpsc::Sender<u64>>>,
    pub(super) subscription_observer: Mutex<Option<std::sync::mpsc::Sender<()>>>,
}

impl Default for SharedWorkbench {
    fn default() -> Self {
        Self {
            state: Mutex::new(VersionedViewState::default()),
            subscribers: Mutex::new(Vec::new()),
            subscription_observer: Mutex::new(None),
        }
    }
}

impl sf_protocol::workbench::WorkbenchConnection for SharedWorkbench {
    fn get(&self, _: &WorkspaceId) -> Result<VersionedViewState, String> {
        Ok(self.state.lock().unwrap().clone())
    }

    fn update(
        &self,
        _: &WorkspaceId,
        expected: u64,
        view: ConversationViewState,
    ) -> Result<sf_protocol::workbench::WorkbenchUpdate, String> {
        let result = {
            let mut state = self.state.lock().unwrap();
            match state.update(expected, view) {
                Ok(_) => Ok(sf_protocol::workbench::WorkbenchUpdate::Updated(
                    state.clone(),
                )),
                Err(sf_protocol::workbench::ViewUpdateError::Conflict { .. }) => Ok(
                    sf_protocol::workbench::WorkbenchUpdate::Conflict(state.clone()),
                ),
                Err(_) => Err("overflow".into()),
            }
        };
        if let Ok(sf_protocol::workbench::WorkbenchUpdate::Updated(state)) = &result {
            self.subscribers
                .lock()
                .unwrap()
                .retain(|subscriber| subscriber.send(state.revision).is_ok());
        }
        result
    }

    fn subscribe(
        &self,
        _: &WorkspaceId,
    ) -> Result<Box<dyn sf_protocol::workbench::WorkbenchSubscription>, String> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.subscribers.lock().unwrap().push(sender);
        if let Some(observer) = self.subscription_observer.lock().unwrap().take() {
            let _ = observer.send(());
        }
        Ok(Box::new(SharedSubscription(receiver)))
    }
}

pub(super) struct SharedSubscription(std::sync::mpsc::Receiver<u64>);

impl sf_protocol::workbench::WorkbenchSubscription for SharedSubscription {
    fn recv_timeout(&mut self, timeout: std::time::Duration) -> Result<Option<u64>, String> {
        match self.0.recv_timeout(timeout) {
            Ok(revision) => Ok(Some(revision)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err("subscription closed".into())
            }
        }
    }
}

pub(super) fn tabs_view(tabs: &[&str]) -> ConversationViewState {
    use sf_protocol::workbench::{TabRef, ZoneLayoutViewState, ZonePanelViewState, ZoneViewState};
    let tabs = tabs
        .iter()
        .map(|id| TabRef::Document {
            id: DocumentId::new(*id),
        })
        .collect::<Vec<_>>();
    ConversationViewState {
        layout: Some(ZoneLayoutViewState {
            version: sf_protocol::workbench::ZONE_LAYOUT_VERSION,
            zones: vec![ZoneViewState {
                position: "main".to_owned(),
                open: true,
                extent_ratio: 1.0,
                layout: None,
                panels: vec![ZonePanelViewState {
                    id: "panel".to_owned(),
                    active_tab: tabs.first().cloned(),
                    tabs,
                    pinned_tabs: Vec::new(),
                    open: true,
                }],
            }],
            bottom_span_left: false,
            bottom_span_right: false,
        }),
        ..Default::default()
    }
}

pub(super) fn tab_ids(view: &ConversationViewState) -> Vec<&str> {
    use sf_protocol::workbench::TabRef;
    view.layout
        .as_ref()
        .and_then(|layout| layout.zones.first())
        .and_then(|zone| zone.panels.first())
        .map(|panel| {
            panel
                .tabs
                .iter()
                .map(|tab| match tab {
                    TabRef::Document { id } => id.as_str(),
                    _ => "",
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn wait_for_workbench(
    watch: &WorkbenchWatch,
    previous: u64,
) -> (u64, ConversationViewState) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        if let Some(found) = watch.take_if_changed(previous) {
            return found;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("Workbenchの変更が公開されませんでした");
}

pub(super) fn conversation_record(root: &Path) -> ConversationRecord {
    ConversationRecord {
        id: ConversationId::new("conversation-1"),
        title: "Web".to_owned(),
        workspace: WorkspaceViewState {
            root: Some(root.to_owned()),
            open_documents: Vec::new(),
            active_path: None,
            active_document_id: None,
        },
        view: ConversationViewState::default(),
        terminals: Vec::new(),
        sub_root: None,
        active_worktree: None,
        source_role: sf_workspace::client_state::SourceRole::Primary,
        other_workspace: None,
        other_terminals: Vec::new(),
        parked_sources: Vec::new(),
    }
}

pub(super) fn view_with_active_tabs() -> ConversationViewState {
    tabs_view(&["doc-a", "doc-b"])
}

pub(super) fn active_tab_id(view: &ZoneLayoutViewState) -> Option<&str> {
    use sf_protocol::workbench::TabRef;
    match view.zones[0].panels[0].active_tab.as_ref() {
        Some(TabRef::Document { id }) => Some(id.as_str()),
        _ => None,
    }
}

pub(super) fn assert_shared_view_has_no_active_tabs(view: &ConversationViewState) {
    let layout = view.layout.as_ref().unwrap();
    assert_eq!(active_tab_id(layout), None);
    assert_eq!(tab_ids(view), ["doc-a", "doc-b"]);
}
