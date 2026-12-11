use std::path::PathBuf;

use sf_protocol::document::{Document, Encoding, Revision};
use sf_protocol::editor_core::{DocumentId, SessionId, WorkspaceId};
use sf_protocol::wire::{
    DocumentEncoding, DocumentId as ApiDocumentId, EventSequence, Revision as ApiRevision,
    SessionId as ApiSessionId, WorkspaceId as ApiWorkspaceId, WorkspaceSummary,
};

use super::*;
use crate::client_state::web_replica::{DocumentState, ROOT};

fn workspace(value: &str) -> WorkspaceId {
    WorkspaceId::new(value)
}

fn cached(id: &WorkspaceId, text: &str) -> CachedWorkspace {
    let mut replica = Replica::new(id.clone(), Vec::new(), Some(SessionId::new("session")));
    replica.next = 7;
    replica.documents.insert(
        DocumentId::new("web-1"),
        DocumentState {
            host: Some(ApiDocumentId::try_new("document-1").unwrap()),
            path: Some(PathBuf::from(ROOT).join("README.md")),
            document: Document::from_snapshot(
                Some(PathBuf::from(ROOT).join("README.md")),
                text.to_owned(),
                Encoding::Utf8,
                Revision::new(1),
                false,
            ),
            acked: text.to_owned(),
            host_revision: ApiRevision::new(1),
            loaded: true,
            external_change: ExternalChange::Unchanged,
            owner: None,
        },
    );
    CachedWorkspace { replica }
}

fn wire_document(content: &str) -> DocumentSnapshot {
    DocumentSnapshot {
        document_id: ApiDocumentId::try_new("document-1").unwrap(),
        workspace_id: ApiWorkspaceId::try_new("workspace-a").unwrap(),
        path: Some(
            sf_protocol::workspace::WorkspaceRelativePath::from_path(std::path::Path::new(
                "README.md",
            ))
            .unwrap(),
        ),
        content: content.to_owned(),
        encoding: DocumentEncoding::Utf8,
        revision: ApiRevision::new(2),
        dirty: false,
        can_undo: false,
        can_redo: false,
        external_change: DocumentExternalChange::Unchanged,
        owner: None,
    }
}

include!("part1.rs");
