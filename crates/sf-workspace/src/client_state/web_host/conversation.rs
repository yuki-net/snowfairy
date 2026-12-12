//! 共有 Workspace view と Web の ConversationRepository 実装。

use std::path::{Path, PathBuf};

use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::wire::WorkspaceRelativePath;
use sf_protocol::workbench::ConversationViewState;
use sf_protocol::workspace::WorkspaceError;

use super::ROOT;
use super::backend::{WebBackend, ensure_mutation_allowed};
use super::session::BACKEND;
use crate::client_state::web_switch::Command;
use crate::client_state::{ConversationRecord, Project, WorkspaceViewState};

fn workspace_from_shared(
    shared: &sf_protocol::workbench::SharedWorkspaceView,
    expected: &WorkspaceId,
    root: PathBuf,
) -> Result<crate::client_state::WorkspaceViewState, WorkspaceError> {
    if &shared.workspace_id != expected {
        return Err(WorkspaceError::new("Workspace IDが一致しません"));
    }
    let documents = shared
        .open_documents
        .iter()
        .map(|view| crate::client_state::DocumentViewState {
            document_id: view.document_id.clone(),
            path: view
                .path
                .as_ref()
                .map(|path| root.join(path.as_str()))
                .unwrap_or_default(),
            cursor_char: usize::try_from(view.cursor_char).unwrap_or(usize::MAX),
            selection_start: usize::try_from(view.selection_start).unwrap_or(usize::MAX),
            selection_end: usize::try_from(view.selection_end).unwrap_or(usize::MAX),
            scroll_x: view.scroll_x,
            scroll_y: view.scroll_y,
            draft_content: view.draft_content.clone(),
        })
        .collect();
    Ok(crate::client_state::WorkspaceViewState {
        root: Some(root),
        open_documents: documents,
        active_path: shared
            .active_path
            .as_ref()
            .map(|path| Path::new(ROOT).join(path.as_str())),
        active_document_id: shared.active_document_id.clone(),
    })
}

fn shared_workspace(
    snapshot: &crate::client_state::WorkspaceViewState,
    workspace_id: WorkspaceId,
) -> Result<sf_protocol::workbench::SharedWorkspaceView, WorkspaceError> {
    // wasmにはOSのpath意味論が無いため、絶対path検証を通さず同じ変換だけを行う。
    let root = snapshot
        .root
        .as_ref()
        .ok_or_else(|| WorkspaceError::new("Workspaceがありません"))?;
    let relative = |path: &Path| -> Result<WorkspaceRelativePath, WorkspaceError> {
        let path = path
            .strip_prefix(root)
            .map_err(|_| WorkspaceError::new("Workspace外のpathは共有できません"))?;
        WorkspaceRelativePath::from_path(path)
            .map_err(|error| WorkspaceError::new(error.to_string()))
    };
    let documents = snapshot
        .open_documents
        .iter()
        .map(|view| {
            Ok(sf_protocol::workbench::SharedDocumentView {
                document_id: view.document_id.clone(),
                path: (!view.path.as_os_str().is_empty())
                    .then(|| relative(&view.path))
                    .transpose()?,
                cursor_char: u64::try_from(view.cursor_char)
                    .map_err(|_| WorkspaceError::new("カーソル位置が範囲外です"))?,
                selection_start: u64::try_from(view.selection_start)
                    .map_err(|_| WorkspaceError::new("選択位置が範囲外です"))?,
                selection_end: u64::try_from(view.selection_end)
                    .map_err(|_| WorkspaceError::new("選択位置が範囲外です"))?,
                scroll_x: view.scroll_x,
                scroll_y: view.scroll_y,
                draft_content: view.draft_content.clone(),
            })
        })
        .collect::<Result<Vec<_>, WorkspaceError>>()?;
    Ok(sf_protocol::workbench::SharedWorkspaceView {
        workspace_id,
        open_documents: documents,
        active_path: snapshot.active_path.as_deref().map(relative).transpose()?,
        active_document_id: snapshot.active_document_id.clone(),
    })
}

/// 接続時に取得したHostのWorkbenchから、UIへ復元するレイアウト。
pub fn restore_view() -> Option<sf_protocol::workbench::ConversationViewState> {
    BACKEND.with(|backend| {
        let backend = backend.borrow();
        let state = backend.as_ref()?;
        let replica = state.replica.borrow();
        let view = replica
            .workbench
            .confirmed()
            .and_then(|versioned| versioned.view.as_ref())?
            .clone();
        Some(sf_protocol::workbench::ConversationViewState {
            workspace: None,
            ..view
        })
    })
}

/// 接続時に取得したHostのWorkbenchから、UIへ復元する文書状態を作る。
pub fn restore_snapshot(root: PathBuf) -> Option<crate::client_state::WorkspaceViewState> {
    BACKEND.with(|backend| {
        let backend = backend.borrow();
        let state = backend.as_ref()?;
        let replica = state.replica.borrow();
        let shared = replica
            .workbench
            .confirmed()
            .and_then(|versioned| versioned.view.as_ref())
            .and_then(|view| view.workspace.as_ref())?;
        workspace_from_shared(shared, &replica.workspace, root).ok()
    })
}

impl crate::client_state::ConversationRepository for WebBackend {
    fn load(&self) -> Result<crate::client_state::ConversationState, WorkspaceError> {
        self.with(|state| {
            let replica = state.replica.borrow();
            let Some(view) = replica
                .workbench
                .confirmed()
                .and_then(|versioned| versioned.view.as_ref())
            else {
                return Ok((Vec::new(), Vec::new(), None));
            };
            let Some(workspace) = view.workspace.as_ref().and_then(|shared| {
                workspace_from_shared(shared, &replica.workspace, PathBuf::from(ROOT)).ok()
            }) else {
                return Ok((Vec::new(), Vec::new(), None));
            };
            let id = sf_protocol::editor_core::ConversationId::new("web-conversation");
            let record = ConversationRecord {
                id: id.clone(),
                title: "Web".to_owned(),
                workspace,
                view: ConversationViewState {
                    workspace: None,
                    ..view.clone()
                },
                terminals: Vec::new(),
                sub_root: None,
                active_worktree: None,
                source_role: crate::client_state::SourceRole::Primary,
                other_workspace: None,
                other_terminals: Vec::new(),
                parked_sources: Vec::new(),
            };
            Ok((Vec::new(), vec![record], Some(id)))
        })
        .map_err(WorkspaceError::new)?
    }

    fn save(
        &self,
        _: &crate::client_state::ConversationState,
        _: &[Project],
        records: &[ConversationRecord],
        active: &sf_protocol::editor_core::ConversationId,
    ) -> Result<(), WorkspaceError> {
        self.with(|state| {
            ensure_mutation_allowed().map_err(|error| WorkspaceError::new(error.to_string()))?;
            let record = records
                .iter()
                .find(|record| &record.id == active)
                .or_else(|| records.first())
                .ok_or_else(|| WorkspaceError::new("保存するConversationがありません"))?;
            let replica = state.replica.borrow();
            // Host で確定していない状態から Workbench を作らない。
            let Some(confirmed) = replica.workbench.confirmed() else {
                return Ok(());
            };
            // 文書保存は Host の構造を保ち、共有する文書状態だけを現在値にする（#418）。
            let workspace = shared_workspace(&record.workspace, replica.workspace.clone())?;
            let Some(view) =
                crate::client_state::workbench_sync::document_save_view(Some(confirmed), workspace)
            else {
                return Ok(());
            };
            // 確定済み・送信待ちのどちらとも同一なら、非同期キューの重複送信を抑止する。
            if crate::client_state::workbench_sync::is_confirmed(Some(confirmed), &view)
                || crate::client_state::workbench_sync::is_pending(
                    replica.workbench.pending(),
                    &view,
                )
            {
                return Ok(());
            }
            let _ = state.commands.unbounded_send(Command::SaveWorkbench {
                view,
                intent: sf_protocol::workbench::WorkbenchSaveIntent::Autosave,
            });
            Ok(())
        })
        .map_err(WorkspaceError::new)?
    }

    fn publish_workbench(
        &self,
        view: &ConversationViewState,
        workspace: &WorkspaceViewState,
    ) -> Result<(), WorkspaceError> {
        self.with(|state| {
            ensure_mutation_allowed().map_err(|error| WorkspaceError::new(error.to_string()))?;
            let replica = state.replica.borrow();
            let Some(confirmed) = replica.workbench.confirmed() else {
                return Err(WorkspaceError::new("Workbenchが初期化されていません"));
            };
            // 明示的な表示変更だけが新しい構造を送る。
            let workspace = shared_workspace(workspace, replica.workspace.clone())?;
            let shared = crate::client_state::workbench_sync::explicit_view(view, workspace);
            // 確定済み・送信待ちのどちらとも同一なら、非同期キューの重複送信を抑止する。
            if crate::client_state::workbench_sync::is_confirmed(Some(confirmed), &shared)
                || crate::client_state::workbench_sync::is_pending(
                    replica.workbench.pending(),
                    &shared,
                )
            {
                return Ok(());
            }
            let _ = state.commands.unbounded_send(Command::SaveWorkbench {
                view: shared,
                intent: sf_protocol::workbench::WorkbenchSaveIntent::Explicit,
            });
            Ok(())
        })
        .map_err(WorkspaceError::new)?
    }

    fn accept_workbench_remote(&self) -> Result<Option<ConversationViewState>, WorkspaceError> {
        self.with(|state| {
            let state = state
                .replica
                .borrow_mut()
                .workbench
                .accept_remote()
                .map_err(WorkspaceError::new)?;
            let mut view = state
                .view
                .ok_or_else(|| WorkspaceError::new("HostのWorkbench状態が不正です"))?;
            view.workspace = None;
            Ok(Some(view))
        })
        .map_err(WorkspaceError::new)?
    }

    fn retry_workbench_local(&self) -> Result<(), WorkspaceError> {
        self.with(|state| {
            ensure_mutation_allowed().map_err(|error| WorkspaceError::new(error.to_string()))?;
            state
                .commands
                .unbounded_send(Command::RetryWorkbenchLocal)
                .map_err(|_| WorkspaceError::new("Hostのコマンドを送信できません"))
        })
        .map_err(WorkspaceError::new)?
    }
}
