use std::sync::{Arc, Mutex};

use ::sf_protocol::workspace::WorkspaceError;
use sf_app_core::client_state::{
    ConversationRecord, ConversationRepository, ConversationState, Project, WorkbenchSync,
    WorkbenchWatch,
};
use sf_protocol::ids::{ConversationId, WorkspaceId};

use crate::adapter::persistence::{HostConversationRepository, LocalConversationRepository};

use super::support::*;

struct ObservingLocal {
    workbench: Arc<SharedWorkbench>,
    revision_during_save: Mutex<Option<u64>>,
}

impl ConversationRepository for ObservingLocal {
    fn load(&self) -> Result<ConversationState, WorkspaceError> {
        Ok(Default::default())
    }

    fn save(
        &self,
        _: &ConversationState,
        _: &[Project],
        _: &[ConversationRecord],
        _: &ConversationId,
    ) -> Result<(), WorkspaceError> {
        *self.revision_during_save.lock().unwrap() =
            Some(self.workbench.state.lock().unwrap().revision);
        Ok(())
    }
}

#[test]
fn repository_save_notifies_the_host_before_writing_local_state() {
    let directory = tempfile::tempdir().unwrap();
    let workbench = Arc::new(SharedWorkbench::default());
    let local = Arc::new(ObservingLocal {
        workbench: workbench.clone(),
        revision_during_save: Mutex::new(None),
    });
    let workspace = WorkspaceId::new("workspace-1");
    let repository =
        HostConversationRepository::new(local.clone(), workbench, WorkbenchWatch::new());
    repository.set_workspace(Some(&workspace));
    let record = conversation_record(directory.path());

    repository
        .save(
            &Default::default(),
            &[],
            std::slice::from_ref(&record),
            &record.id,
        )
        .unwrap();

    assert_eq!(
        *local.revision_during_save.lock().unwrap(),
        Some(1),
        "ローカル保存の開始前にHostへ通知されていません"
    );
}

#[test]
fn remote_tab_changes_are_published_and_advance_the_next_local_save() {
    let directory = tempfile::tempdir().unwrap();
    let local = Arc::new(LocalConversationRepository::new(
        directory.path().join("conversations.json"),
    ));
    let workbench = Arc::new(SharedWorkbench::default());
    let workspace = WorkspaceId::new("workspace-1");
    let watch = WorkbenchWatch::new();
    let (subscribed, subscription) = std::sync::mpsc::channel();
    *workbench.subscription_observer.lock().unwrap() = Some(subscribed);
    let repository = HostConversationRepository::new(local, workbench.clone(), watch.clone());
    repository.set_workspace(Some(&workspace));
    subscription
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("Workbench購読が開始されませんでした");

    let mut remote = WorkbenchSync::new(workbench.clone());
    remote.open(workspace).unwrap();

    for (expected_revision, tabs) in [
        (1, vec!["doc-a", "doc-b"]),
        (2, vec!["doc-b", "doc-a"]),
        (3, vec!["doc-b"]),
    ] {
        assert!(matches!(
            remote.save(tabs_view(&tabs)).unwrap(),
            sf_app_core::client_state::WorkbenchSyncResult::Updated(_)
        ));
        let (revision, view) = wait_for_workbench(&watch, expected_revision - 1);
        assert_eq!(revision, expected_revision);
        assert_eq!(tab_ids(&view), tabs);
    }

    // リモート変更を取り込んだrevisionでローカル保存が通り、競合しない。
    let record = conversation_record(directory.path());
    repository
        .save(
            &Default::default(),
            &[],
            std::slice::from_ref(&record),
            &record.id,
        )
        .unwrap();
    assert_eq!(workbench.state.lock().unwrap().revision, 4);
}
