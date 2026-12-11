//! Web と Desktop の同時パネル・タブ操作における Workbench 自動収束。
//!
//! 親 Issue #620 / 子 Issue #623 の結合テスト。実 Host に対して
//! Web 役（autosave / explicit の両意図）と Desktop 役の二つの `WorkbenchSync` を
//! 同時接続させ、以下を確かめる。
//! - 競合時に手動解決待ちの永続ロックに入らず、即座に自動収束すること。
//! - 競合後も `refresh` でリモートの最新値を取り込め、ライブ同期が継続すること。
//! - 文書保存（autosave）が他クライアントのレイアウトを巻き戻さないこと（#418）。
//! - `save_with_intent` が競合を `Err` で返さないこと（右下通知の原因にならない）。
//!
//! ブラウザー操作の Playwright 基盤はリポジトリに無いため、Host 境界での
//! 同時接続テストを E2E 相当の検証とする。Web 側の非同期キュー・UI ガードは
//! `sf-workspace` と `sf-app` の単体テストでカバーする。

use sf_protocol::editor_core::{DocumentId, WorkspaceId};
use sf_protocol::workbench::{
    SharedDocumentView, TabRef, WorkbenchSaveIntent, ZoneLayoutViewState, ZonePanelViewState,
    ZoneViewState,
};
use sf_workspace::client_state::{
    ConversationViewState, SharedWorkspaceView, WorkbenchSync, WorkbenchSyncResult,
};

fn tabs_view(tabs: &[&str]) -> ConversationViewState {
    let tabs = tabs
        .iter()
        .map(|id| TabRef::Document {
            id: DocumentId::new(*id),
        })
        .collect::<Vec<_>>();
    ConversationViewState {
        layout: Some(ZoneLayoutViewState {
            version: sf_workspace::client_state::ZONE_LAYOUT_VERSION,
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

fn tab_ids(view: &ConversationViewState) -> Vec<String> {
    view.layout
        .as_ref()
        .and_then(|layout| layout.zones.first())
        .and_then(|zone| zone.panels.first())
        .map(|panel| {
            panel
                .tabs
                .iter()
                .map(|tab| match tab {
                    TabRef::Document { id } => id.as_str().to_owned(),
                    _ => String::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn shared_workspace(workspace: &WorkspaceId) -> SharedWorkspaceView {
    SharedWorkspaceView {
        workspace_id: workspace.clone(),
        open_documents: vec![SharedDocumentView {
            document_id: Some(DocumentId::new("doc")),
            path: None,
            cursor_char: 0,
            selection_start: 0,
            selection_end: 0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            draft_content: None,
        }],
        active_path: None,
        active_document_id: None,
    }
}

fn updated(result: WorkbenchSyncResult) -> sf_protocol::workbench::VersionedViewState {
    match result {
        WorkbenchSyncResult::Updated(snapshot) => snapshot,
        WorkbenchSyncResult::Conflict(snapshot) => {
            panic!("競合が自動収束せず Conflict が返りました: {snapshot:?}")
        }
    }
}

/// Web と Desktop が同時にパネル・タブを操作しても、エラー通知なしに最新へ収束する。
#[test]
fn web_and_desktop_panel_operations_converge_without_error_notifications() {
    use std::sync::Arc;
    let host = sf_host::BackendHost::start().unwrap();
    let root = tempfile::tempdir().unwrap();
    let mut probe = sf_editor::state::EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        Arc::new(ViewStore::default()),
        host.documents(),
    );
    probe
        .open_workspace(root.path().to_owned())
        .expect("workspace を開ける");
    let workspace = probe.workspace_id().cloned().expect("workspace id がある");
    let connection = sf_host::BackendClient::from(host.clone()).workbench();
    let mut desktop = WorkbenchSync::new(connection.clone());
    let mut web = WorkbenchSync::new(connection);
    desktop.open(workspace.clone()).unwrap();
    web.open(workspace.clone()).unwrap();

    // Desktop がパネル操作（明示的変更）を共有する。
    let first = updated(
        desktop
            .save_with_intent(
                tabs_view(&["doc-a", "doc-b"]),
                WorkbenchSaveIntent::Explicit,
            )
            .unwrap(),
    );
    assert_eq!(tab_ids(first.view.as_ref().unwrap()), ["doc-a", "doc-b"]);

    // Web は古い確定値のままタブ操作し、競合する。自動再送で収束し、Err にならない。
    let local = tabs_view(&["doc-web"]);
    let converged = updated(
        web.save_with_intent(local.clone(), WorkbenchSaveIntent::Explicit)
            .unwrap(),
    );
    assert_eq!(tab_ids(converged.view.as_ref().unwrap()), ["doc-web"]);
    assert!(web.pending().is_none());
    assert!(web.conflict().is_none());

    // 競合後も Desktop 側のライブ同期は継続し、Web の変更を取り込める。
    let applied = desktop
        .refresh()
        .unwrap()
        .expect("Web の変更を Desktop が取り込めます");
    assert_eq!(tab_ids(applied.view.as_ref().unwrap()), ["doc-web"]);

    // 逆向きの同時操作でも収束する。
    let back = updated(
        desktop
            .save_with_intent(tabs_view(&["doc-final"]), WorkbenchSaveIntent::Explicit)
            .unwrap(),
    );
    assert_eq!(tab_ids(back.view.as_ref().unwrap()), ["doc-final"]);
    let applied = web
        .refresh()
        .unwrap()
        .expect("Desktop の変更を Web が取り込めます");
    assert_eq!(tab_ids(applied.view.as_ref().unwrap()), ["doc-final"]);
    assert!(desktop.pending().is_none());
    assert!(web.pending().is_none());
}

/// 文書保存（autosave）の競合はリモートレイアウトを採用し、巻き戻さない。
#[test]
fn autosave_conflicts_do_not_rewind_the_other_clients_layout() {
    use std::sync::Arc;
    let host = sf_host::BackendHost::start().unwrap();
    let root = tempfile::tempdir().unwrap();
    let mut probe = sf_editor::state::EditorSession::new_empty(
        host.workspaces(),
        Arc::new(NoDialog),
        Arc::new(ViewStore::default()),
        host.documents(),
    );
    probe
        .open_workspace(root.path().to_owned())
        .expect("workspace を開ける");
    let workspace = probe.workspace_id().cloned().expect("workspace id がある");
    let connection = sf_host::BackendClient::from(host.clone()).workbench();
    let mut desktop = WorkbenchSync::new(connection.clone());
    let mut web = WorkbenchSync::new(connection);
    desktop.open(workspace.clone()).unwrap();
    web.open(workspace.clone()).unwrap();

    updated(
        desktop
            .save_with_intent(tabs_view(&["doc-desktop"]), WorkbenchSaveIntent::Explicit)
            .unwrap(),
    );
    web.refresh()
        .unwrap()
        .expect("Desktop の変更を Web が取り込む");
    // Desktop がさらに進めた後に、Web が古い確定値で文書保存する。
    updated(
        desktop
            .save_with_intent(tabs_view(&["doc-desktop-2"]), WorkbenchSaveIntent::Explicit)
            .unwrap(),
    );
    let stale = web
        .document_save_view(shared_workspace(&workspace))
        .expect("文書保存の view を作れます");
    let converged = updated(
        web.save_with_intent(stale, WorkbenchSaveIntent::Autosave)
            .unwrap(),
    );
    assert_eq!(
        tab_ids(converged.view.as_ref().unwrap()),
        ["doc-desktop-2"],
        "自動保存で Desktop のレイアウトを巻き戻しました"
    );

    // 両者が最新へ収束し、未確定値も競合も残らない。
    let applied = desktop.refresh().unwrap();
    assert!(applied.is_none() || web.conflict().is_none());
    assert!(web.pending().is_none());
    assert!(web.conflict().is_none());
}

#[derive(Default)]
struct ViewStore(std::sync::Mutex<Option<sf_workspace::client_state::WorkspaceViewState>>);

impl sf_workspace::client_state::WorkspaceStateRepository for ViewStore {
    fn load(
        &self,
    ) -> Result<
        Option<sf_workspace::client_state::WorkspaceViewState>,
        sf_protocol::workspace::WorkspaceError,
    > {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(
        &self,
        snapshot: &sf_workspace::client_state::WorkspaceViewState,
    ) -> Result<(), sf_protocol::workspace::WorkspaceError> {
        *self.0.lock().unwrap() = Some(snapshot.clone());
        Ok(())
    }
}

struct NoDialog;

impl sf_workspace::client_state::WorkspaceDialog for NoDialog {
    fn choose_workspace_path(&self) -> Option<std::path::PathBuf> {
        None
    }
    fn choose_save_path(&self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
}
