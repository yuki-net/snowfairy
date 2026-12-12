//! 送信意図別の自動収束とライブ同期継続のテスト（#621）。
//!
//! 競合時に手動解決待ちの永続ロックに入らず、明示的操作は自動再送、
//! バックグラウンド自動保存はリモート採用＋文書状態の載せ直しで収束すること、
//! 競合後もリモート通知の公開を止めないことを確かめる。

use std::time::Duration;

use super::{Store, shared_workspace, tab_ids, tabs_view};
use crate::client_state::workbench_sync::{
    WorkbenchSync, WorkbenchSyncResult, WorkbenchWatch, apply_remote_snapshot,
};
use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::workbench::{
    ConversationViewState, ExplicitResolution, MAX_EXPLICIT_RESENDS, VersionedViewState,
    WorkbenchConnection, WorkbenchReplica, WorkbenchSaveIntent, WorkbenchUpdate,
};

/// `workbench.changed` の正本取得後に、適用できた値は watch へ届く。
/// 競合後もリモートの最新値は公開し、ライブ同期を止めない。
#[test]
fn applied_remote_snapshot_notifies_the_watch_even_during_a_conflict() {
    let snapshot = VersionedViewState {
        revision: 2,
        view: Some(tabs_view(&["doc-remote"])),
    };
    let watch = WorkbenchWatch::new();
    let notified = watch.subscribe();
    let mut replica = WorkbenchReplica::default();
    replica
        .open(VersionedViewState {
            revision: 0,
            view: None,
        })
        .unwrap();

    let applied = apply_remote_snapshot(&mut replica, &watch, snapshot.clone())
        .unwrap()
        .expect("revision が進んだ値が適用されません");
    assert_eq!(applied.revision, 2);
    assert_eq!(
        notified.recv_timeout(Duration::from_secs(1)).unwrap(),
        2,
        "適用した値が watch の購読者へ通知されません"
    );
    let (revision, view) = watch.take_if_changed(0).unwrap();
    assert_eq!(revision, 2);
    assert_eq!(tab_ids(&view), ["doc-remote"]);

    // 未確定のローカル変更があっても、リモートの最新値は watch へ公開して同期を継続する。
    // 複製の未確定値と競合状態は保持したままにする。
    replica
        .stage(tabs_view(&["doc-local"]))
        .expect("未確定値を保持できません");
    let newer = VersionedViewState {
        revision: 3,
        view: Some(tabs_view(&["doc-other"])),
    };
    assert!(
        apply_remote_snapshot(&mut replica, &watch, newer.clone())
            .unwrap()
            .is_none(),
        "競合中の値を確定適用してしまいました"
    );
    assert_eq!(
        notified.recv_timeout(Duration::from_secs(1)).unwrap(),
        3,
        "競合中のリモート値を watch へ公開しません"
    );
    let (revision, view) = watch.take_if_changed(2).unwrap();
    assert_eq!(revision, 3);
    assert_eq!(tab_ids(&view), ["doc-other"]);
    // 未確定値は保持したまま、競合として記録する。
    assert_eq!(replica.conflict(), Some(&newer));
    assert_eq!(replica.pending(), Some(&tabs_view(&["doc-local"])));
}

#[test]
fn explicit_conflict_auto_resends_the_latest_local_change() {
    let store = std::sync::Arc::new(Store::default());
    let workspace = WorkspaceId::new("workspace");
    let mut first = WorkbenchSync::new(store.clone());
    let mut second = WorkbenchSync::new(store);
    first.open(workspace.clone()).unwrap();
    second.open(workspace).unwrap();
    let view = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    assert!(matches!(
        first.save(view.clone()).unwrap(),
        WorkbenchSyncResult::Updated(_)
    ));
    // 明示的操作の競合は手動解決待ちにならず、最新revisionで自動再送して収束する。
    let pending = ConversationViewState::default();
    let resolved = second
        .save_with_intent(pending.clone(), WorkbenchSaveIntent::Explicit)
        .unwrap();
    let WorkbenchSyncResult::Updated(snapshot) = resolved else {
        panic!("明示的操作の競合が自動収束しません");
    };
    assert_eq!(snapshot.revision, 2);
    assert_eq!(snapshot.view, Some(pending.clone()));
    assert!(second.pending().is_none());
    assert!(second.conflict().is_none());
    assert_eq!(second.confirmed().unwrap().revision, 2);
}

#[test]
fn conflict_refresh_does_not_replace_a_newer_observed_state() {
    let store = std::sync::Arc::new(Store::default());
    let workspace = WorkspaceId::new("workspace");
    let mut sync = WorkbenchSync::new(store.clone());
    sync.open(workspace.clone()).unwrap();
    store
        .update(&workspace, 0, ConversationViewState::default())
        .unwrap();
    store
        .update(&workspace, 1, ConversationViewState::default())
        .unwrap();
    let pending = ConversationViewState {
        show_panel_controls: false,
        ..Default::default()
    };
    // 明示的操作は自動再送で収束し、競合ロックを残さない。
    let resolved = sync
        .save_with_intent(pending.clone(), WorkbenchSaveIntent::Autosave)
        .unwrap();
    assert!(matches!(resolved, WorkbenchSyncResult::Updated(_)));
    assert!(sync.pending().is_none());
    assert!(sync.conflict().is_none());
    *store.state.lock().unwrap() = VersionedViewState {
        revision: 1,
        view: Some(ConversationViewState::default()),
    };
    assert!(sync.refresh().is_err());
    assert!(sync.conflict().is_none());
    assert!(sync.pending().is_none());
}

/// 明示的操作の競合は上限回数まで自動再送し、上限超過時はリモート採用で収束する。
#[test]
fn explicit_conflict_resend_stops_at_the_limit_and_adopts_remote() {
    let mut replica = WorkbenchReplica::default();
    replica.open(VersionedViewState::default()).unwrap();
    replica.stage(tabs_view(&["doc-local"])).unwrap();
    let remote = VersionedViewState {
        revision: 1,
        view: Some(tabs_view(&["doc-remote"])),
    };
    replica
        .finish(WorkbenchUpdate::Conflict(remote.clone()))
        .unwrap();
    for _ in 0..MAX_EXPLICIT_RESENDS {
        let next = replica.resolve_explicit_conflict().unwrap();
        assert!(
            matches!(next, ExplicitResolution::Resend(_)),
            "上限前は再送を続ける"
        );
        // 再送も競合した想定で、さらに進んだリモートを記録し直す。
        let revision = replica.confirmed().unwrap().revision + 1;
        replica
            .finish(WorkbenchUpdate::Conflict(VersionedViewState {
                revision,
                view: Some(tabs_view(&["doc-remote"])),
            }))
            .unwrap();
    }
    let adopted = replica.resolve_explicit_conflict().unwrap();
    let ExplicitResolution::Adopted(state) = adopted else {
        panic!("上限超過時はリモート採用で収束する");
    };
    assert!(replica.pending().is_none());
    assert!(replica.conflict().is_none());
    assert_eq!(replica.confirmed(), Some(&state));
}

/// バックグラウンド自動保存の競合はリモートレイアウトを採用し、
/// 自クライアントの共有文書状態だけを載せ直す（#418 の巻き戻し防止）。
#[test]
fn autosave_conflict_keeps_the_remote_layout_and_reattaches_local_documents() {
    let store = std::sync::Arc::new(Store::default());
    let workspace = WorkspaceId::new("workspace");
    let mut desktop = WorkbenchSync::new(store.clone());
    let mut web = WorkbenchSync::new(store.clone());
    desktop.open(workspace.clone()).unwrap();
    web.open(workspace.clone()).unwrap();

    // Desktop が新しいレイアウトを共有した後、Web の自動保存が古い確定値基準で競合する。
    assert!(matches!(
        desktop.save(tabs_view(&["doc-desktop"])).unwrap(),
        WorkbenchSyncResult::Updated(_)
    ));
    web.refresh()
        .unwrap()
        .expect("Desktop の変更を取得できません");
    // Web はリモートを取り込む前に、古い確定値で文書保存の view を組む。
    let stale = web
        .document_save_view(shared_workspace(&workspace))
        .expect("確定値があるのに文書保存の view を作れません");
    // その間に Desktop がさらに進める。
    assert!(matches!(
        desktop.save(tabs_view(&["doc-desktop-2"])).unwrap(),
        WorkbenchSyncResult::Updated(_)
    ));
    // 自動保存の競合はリモート採用＋文書状態の載せ直しで収束し、レイアウトを巻き戻さない。
    let resolved = web
        .save_with_intent(stale, WorkbenchSaveIntent::Autosave)
        .unwrap();
    let WorkbenchSyncResult::Updated(snapshot) = resolved else {
        panic!("自動保存の競合が収束しません");
    };
    assert_eq!(tab_ids(snapshot.view.as_ref().unwrap()), ["doc-desktop-2"]);
    assert!(web.pending().is_none());
    assert!(web.conflict().is_none());
    let host = store.state.lock().unwrap().clone();
    assert_eq!(tab_ids(host.view.as_ref().unwrap()), ["doc-desktop-2"]);
}

/// 送信待ちと同一の値は確定値と同じく送信しない。
#[test]
fn pending_view_is_treated_as_confirmed_for_dedup() {
    let store = std::sync::Arc::new(Store::default());
    let workspace = WorkspaceId::new("workspace");
    let mut sync = WorkbenchSync::new(store.clone());
    sync.open(workspace).unwrap();
    *store.fail.lock().unwrap() = true;
    let pending = tabs_view(&["doc-local"]);
    assert!(sync.save(pending.clone()).is_err());
    assert!(sync.is_pending(&pending));
    assert!(!sync.is_confirmed(&pending));
    *store.fail.lock().unwrap() = false;
}
