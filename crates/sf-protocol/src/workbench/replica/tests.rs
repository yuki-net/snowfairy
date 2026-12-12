use super::*;

#[test]
fn refresh_initializes_an_uninitialized_replica() {
    let mut replica = WorkbenchReplica::default();
    let snapshot = VersionedViewState::default();

    assert_eq!(
        replica.refresh(snapshot.clone()).unwrap(),
        Some(snapshot.clone())
    );

    assert_eq!(replica.confirmed(), Some(&snapshot));
    assert!(replica.pending().is_none());
    assert!(replica.conflict().is_none());
}

#[test]
fn stage_before_initialization_does_not_leave_pending() {
    let mut replica = WorkbenchReplica::default();

    assert!(replica.stage(ConversationViewState::default()).is_err());
    assert!(replica.pending().is_none());
}

#[test]
fn invalid_update_response_preserves_pending_view() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    let pending = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    replica.stage(pending.clone()).unwrap();
    let invalid = VersionedViewState {
        revision: 1,
        view: Some(ConversationViewState::default()),
    };
    assert!(replica.finish(WorkbenchUpdate::Updated(invalid)).is_err());
    assert_eq!(replica.pending(), Some(&pending));
    assert_eq!(replica.confirmed().unwrap().revision, 0);
}

#[test]
fn stale_conflict_response_preserves_pending_view() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    let pending = ConversationViewState::default();
    replica.stage(pending.clone()).unwrap();
    assert!(
        replica
            .finish(WorkbenchUpdate::Conflict(VersionedViewState::default()))
            .is_err()
    );
    assert_eq!(replica.pending(), Some(&pending));
}

#[test]
fn matching_host_state_confirms_a_write_whose_response_was_lost() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    let pending = ConversationViewState::default();
    replica.stage(pending.clone()).unwrap();
    let saved = VersionedViewState {
        revision: 1,
        view: Some(pending),
    };
    assert_eq!(replica.refresh(saved.clone()).unwrap(), Some(saved.clone()));
    assert!(replica.pending().is_none());
    assert!(replica.conflict().is_none());
    assert_eq!(replica.confirmed(), Some(&saved));
}

#[test]
fn inconsistent_snapshot_does_not_discard_pending_view() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    let pending = ConversationViewState::default();
    replica.stage(pending.clone()).unwrap();
    assert!(
        replica
            .refresh(VersionedViewState {
                revision: 2,
                view: None
            })
            .is_err()
    );
    assert_eq!(replica.pending(), Some(&pending));
    assert!(replica.conflict().is_none());
}

#[test]
fn conflict_keeps_pending_until_local_changes_are_retried() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    let pending = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    replica.stage(pending.clone()).unwrap();
    let remote = VersionedViewState {
        revision: 1,
        view: Some(ConversationViewState::default()),
    };
    match replica
        .finish(WorkbenchUpdate::Conflict(remote.clone()))
        .unwrap()
    {
        WorkbenchUpdate::Conflict(snapshot) => assert_eq!(snapshot, remote),
        WorkbenchUpdate::Updated(_) => panic!("競合応答がUpdatedになりました"),
    }
    assert_eq!(replica.pending(), Some(&pending));
    assert_eq!(replica.conflict(), Some(&remote));

    let retried = replica.prepare_retry().unwrap();

    assert_eq!(retried, pending);
    assert_eq!(replica.confirmed(), Some(&remote));
    assert!(replica.conflict().is_none());
    assert!(replica.stage(retried).is_ok());
}

#[test]
fn accept_remote_discards_pending_and_conflict() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    replica.stage(ConversationViewState::default()).unwrap();
    let remote = VersionedViewState {
        revision: 1,
        view: Some(ConversationViewState::default()),
    };
    replica
        .finish(WorkbenchUpdate::Conflict(remote.clone()))
        .unwrap();

    assert_eq!(replica.accept_remote().unwrap(), remote);
    assert!(replica.pending().is_none());
    assert!(replica.conflict().is_none());
    assert_eq!(replica.confirmed(), Some(&remote));
}

#[test]
fn explicit_resolution_resends_until_the_limit_then_adopts_remote() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    replica
        .stage(ConversationViewState {
            show_panel_controls: false,
            ..Default::default()
        })
        .unwrap();
    replica
        .finish(WorkbenchUpdate::Conflict(VersionedViewState {
            revision: 1,
            view: Some(ConversationViewState::default()),
        }))
        .unwrap();
    for _ in 0..MAX_EXPLICIT_RESENDS {
        match replica.resolve_explicit_conflict().unwrap() {
            ExplicitResolution::Resend(WorkbenchWritePlan::Update { .. }) => {}
            _ => panic!("上限前は再送計画を返す"),
        }
        let revision = replica.confirmed().unwrap().revision + 1;
        replica
            .finish(WorkbenchUpdate::Conflict(VersionedViewState {
                revision,
                view: Some(ConversationViewState::default()),
            }))
            .unwrap();
    }
    match replica.resolve_explicit_conflict().unwrap() {
        ExplicitResolution::Adopted(_) => {}
        ExplicitResolution::Resend(_) => panic!("上限超過時は再送しない"),
    }
    assert!(replica.pending().is_none());
    assert!(replica.conflict().is_none());
}

#[test]
fn autosave_resolution_adopts_remote_layout_and_reattaches_documents() {
    use crate::editor_core::WorkspaceId;
    use crate::workbench::workspace_view::SharedWorkspaceView;
    let workspace = WorkspaceId::new("workspace");
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    let local_documents = SharedWorkspaceView {
        workspace_id: workspace.clone(),
        open_documents: vec![],
        active_path: None,
        active_document_id: None,
    };
    let stale = ConversationViewState {
        layout: None,
        show_panel_controls: true,
        workbench: Default::default(),
        workspace: Some(local_documents.clone()),
    };
    replica.stage(stale).unwrap();
    let remote_layout = ConversationViewState {
        layout: None,
        show_panel_controls: false,
        workbench: Default::default(),
        workspace: Some(SharedWorkspaceView {
            workspace_id: workspace.clone(),
            open_documents: vec![],
            active_path: None,
            active_document_id: Some(crate::editor_core::DocumentId::new("remote")),
        }),
    };
    replica
        .finish(WorkbenchUpdate::Conflict(VersionedViewState {
            revision: 1,
            view: Some(remote_layout.clone()),
        }))
        .unwrap();
    let plan = replica
        .resolve_autosave_conflict()
        .unwrap()
        .expect("載せ直し計画を返す");
    let WorkbenchWritePlan::Update { revision, view } = plan else {
        panic!("更新計画を返す");
    };
    assert_eq!(revision, 1);
    assert!(!view.show_panel_controls);
    assert_eq!(view.workspace, Some(local_documents));
}
