//! Web transport が保持するローカル複製と、wire DTO から UI モデルへの変換。
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use std::path::Path;

use sf_protocol::document::{Document, DocumentCache, Encoding, ExternalChange, Revision};
use sf_protocol::ids::{DocumentId, SessionId, WorkspaceId};
use sf_protocol::wire::{
    DocumentEncoding, DocumentId as ApiDocumentId, DocumentSnapshot, Revision as ApiRevision,
    WorkbenchSnapshot, WorkspaceRelativePath,
};
use sf_protocol::workbench::{SharedWorkspaceView, VersionedViewState, WorkbenchReplica};
use sf_protocol::workspace::{FileEntry, FileEntryKind};

/// Web は Host の OS に依存しない仮想 root を使う。
pub const ROOT: &str = "/Snowfairy Host";

pub(crate) struct Replica {
    pub(crate) workspace: WorkspaceId,
    pub(crate) entries: Vec<FileEntry>,
    /// Host へ子の取得を要求した directory。空の directory の再要求を防ぐ。
    pub(crate) loaded_directories: HashSet<PathBuf>,
    pub(crate) documents: HashMap<DocumentId, DocumentState>,
    pub(crate) by_path: HashMap<PathBuf, DocumentId>,
    pub(crate) workbench: WorkbenchReplica,
    pub(crate) next: u64,
    pub(crate) initial: Option<PathBuf>,
    /// この接続の Session。Host の owner と比較して編集可否を決める。
    pub(crate) session: Option<SessionId>,
}

impl Replica {
    pub(crate) fn new(
        workspace: WorkspaceId,
        entries: Vec<FileEntry>,
        session: Option<SessionId>,
    ) -> Self {
        Self {
            workspace,
            entries,
            loaded_directories: HashSet::new(),
            documents: HashMap::new(),
            by_path: HashMap::new(),
            workbench: WorkbenchReplica::default(),
            next: 1,
            initial: None,
            session,
        }
    }
}

pub(crate) fn cache_of(
    local: &DocumentId,
    document: &Document,
    external_change: ExternalChange,
    owner: Option<&SessionId>,
    session: Option<&SessionId>,
) -> DocumentCache {
    DocumentCache {
        reused: true,
        id: local.clone(),
        document: document.clone(),
        can_undo: document.can_undo(),
        can_redo: document.can_redo(),
        external_change,
        owner: owner.cloned(),
        is_owner: owner
            .zip(session)
            .is_some_and(|(owner, session)| owner == session),
    }
}

/// wire の owner を UI 側の Session に変換する。
pub(crate) fn owner_of(snapshot: &DocumentSnapshot) -> Option<SessionId> {
    snapshot
        .owner
        .as_ref()
        .map(|owner| SessionId::new(owner.as_str()))
}

pub(crate) fn versioned_workbench(snapshot: WorkbenchSnapshot) -> Option<VersionedViewState> {
    let state = VersionedViewState {
        revision: snapshot.revision,
        view: serde_json::from_value(snapshot.view).ok(),
    };
    state.is_consistent().then_some(state)
}

pub(crate) struct DocumentState {
    pub(crate) host: Option<ApiDocumentId>,
    pub(crate) path: Option<PathBuf>,
    pub(crate) document: Document,
    pub(crate) acked: String,
    pub(crate) host_revision: ApiRevision,
    pub(crate) loaded: bool,
    pub(crate) external_change: ExternalChange,
    pub(crate) owner: Option<SessionId>,
}

pub(crate) fn local_id(replica: &mut Replica) -> DocumentId {
    let id = DocumentId::new(format!("web-{}", replica.next));
    replica.next += 1;
    id
}

pub(crate) fn document_from_snapshot(
    snapshot: &DocumentSnapshot,
    path: Option<PathBuf>,
) -> Document {
    Document::from_snapshot(
        path,
        snapshot.content.clone(),
        match snapshot.encoding {
            DocumentEncoding::Utf8 => Encoding::Utf8,
            DocumentEncoding::Utf8Bom => Encoding::Utf8Bom,
            DocumentEncoding::Utf16Le => Encoding::Utf16Le,
            DocumentEncoding::Utf16Be => Encoding::Utf16Be,
        },
        Revision::new(snapshot.revision.number()),
        snapshot.dirty,
    )
}

/// 初回表示の先読み計画。
///
/// `Active` は Workbench 共有状態の active 文書 1 件（本文の byte 上限の対象外）、
/// `Initial` は共有状態が無い場合だけ使う initial 文書（`MAX_PRELOAD_BYTES` の対象）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PreloadPlan {
    Active(PathBuf, WorkspaceRelativePath),
    Initial(PathBuf, WorkspaceRelativePath),
}

/// 初回表示に必要な最小限の先読み対象を選ぶ。
///
/// 共有タブ構成がある場合は active 文書だけを対象にする。それ以外のタブは復元時の
/// `Command::Open` で遅延読み込みするため初回描画には含めない。共有状態が無い場合だけ
/// README.md（無ければ先頭のファイル）を initial 文書として返す。
/// 既に複製へ読み込み済みの path は対象外にする。
pub(crate) fn preload_plan(replica: &Replica) -> Option<PreloadPlan> {
    let shared = replica
        .workbench
        .confirmed()
        .and_then(|state| state.view.as_ref())
        .and_then(|view| view.workspace.as_ref());
    if let Some(shared) = shared {
        return active_document(shared)
            .filter(|(path, _)| !replica.by_path.contains_key(path))
            .map(|(path, relative)| PreloadPlan::Active(path, relative));
    }
    first_file(replica)
        .filter(|(path, _)| !replica.by_path.contains_key(path))
        .map(|(path, relative)| PreloadPlan::Initial(path, relative))
}

/// 共有状態の active 文書。active_path を優先し、無ければ active_document_id に合う開文書を使う。
fn active_document(shared: &SharedWorkspaceView) -> Option<(PathBuf, WorkspaceRelativePath)> {
    let target = |relative: &WorkspaceRelativePath| {
        (Path::new(ROOT).join(relative.as_str()), relative.clone())
    };
    if let Some(active) = &shared.active_path {
        return Some(target(active));
    }
    let id = shared.active_document_id.as_ref()?;
    let document = shared
        .open_documents
        .iter()
        .find(|document| document.document_id.as_ref() == Some(id))?;
    Some(target(document.path.as_ref()?))
}

/// README.md を優先し、無ければ先頭のファイルを initial 文書として選ぶ。
fn first_file(replica: &Replica) -> Option<(PathBuf, WorkspaceRelativePath)> {
    let entry = replica
        .entries
        .iter()
        .find(|entry| {
            entry.kind == FileEntryKind::File && entry.relative_path == Path::new("README.md")
        })
        .or_else(|| {
            replica
                .entries
                .iter()
                .find(|entry| entry.kind == FileEntryKind::File)
        })?;
    let relative = WorkspaceRelativePath::from_path(&entry.relative_path).ok()?;
    Some((entry.path.clone(), relative))
}

mod replica_planning;
#[cfg(target_arch = "wasm32")]
pub(crate) use replica_planning::diff_chars;
