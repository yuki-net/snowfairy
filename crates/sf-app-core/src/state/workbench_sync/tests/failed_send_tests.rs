use super::*;

impl WorkbenchConnection for Store {
    fn get(&self, _: &WorkspaceId) -> Result<VersionedViewState, String> {
        Ok(self.state.lock().unwrap().clone())
    }
    fn update(
        &self,
        _: &WorkspaceId,
        expected: u64,
        view: ConversationViewState,
    ) -> Result<WorkbenchUpdate, String> {
        if *self.fail.lock().unwrap() {
            return Err("offline".into());
        }
        let mut state = self.state.lock().unwrap();
        if state.update(expected, view).is_err() {
            return Ok(WorkbenchUpdate::Conflict(state.clone()));
        }
        Ok(WorkbenchUpdate::Updated(state.clone()))
    }
    fn subscribe(&self, _: &WorkspaceId) -> Result<Box<dyn WorkbenchSubscription>, String> {
        Err("unused".into())
    }
}

#[test]
fn failed_send_preserves_pending_changes_and_detects_new_remote_state() {
    let store = Arc::new(Store::default());
    let workspace = WorkspaceId::new("workspace");
    let mut sync = WorkbenchSync::new(store.clone());
    sync.open(workspace.clone()).unwrap();
    *store.fail.lock().unwrap() = true;
    let pending = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    assert!(sync.save(pending.clone()).is_err());
    *store.fail.lock().unwrap() = false;
    store
        .update(&workspace, 0, ConversationViewState::default())
        .unwrap();
    assert!(sync.refresh().unwrap().is_none());
    assert_eq!(sync.pending(), Some(&pending));
    assert_eq!(sync.conflict().unwrap().revision, 1);
    let accepted = sync.accept_remote().unwrap();
    assert_eq!(accepted.revision, 1);
    assert!(sync.pending().is_none());
    assert!(sync.conflict().is_none());
}

#[test]
fn reconnect_retains_pending_and_retries_with_the_new_connection() {
    let old = Arc::new(Store::default());
    let replacement = Arc::new(Store::default());
    let mut sync = WorkbenchSync::new(old.clone());
    sync.open(WorkspaceId::new("workspace")).unwrap();
    *old.fail.lock().unwrap() = true;
    let pending = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    assert!(sync.save(pending.clone()).is_err());
    assert!(sync.reconnect(replacement.clone()).unwrap().is_none());
    assert_eq!(sync.pending(), Some(&pending));
    assert!(matches!(
        sync.retry_pending().unwrap(),
        WorkbenchSyncResult::Updated(_)
    ));
    assert_eq!(replacement.state.lock().unwrap().view, Some(pending));
    assert!(sync.pending().is_none());
}
