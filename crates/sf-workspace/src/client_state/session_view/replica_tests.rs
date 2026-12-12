use super::*;
use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::workbench::WorkspaceView;

fn view(active: &str) -> WorkspaceView {
    WorkspaceView {
        open_documents: vec![sf_protocol::workbench::WorkspaceDocumentView {
            document_id: Some(sf_protocol::editor_core::DocumentId::new(active)),
            ..Default::default()
        }],
        active_path: None,
        active_document_id: Some(sf_protocol::editor_core::DocumentId::new(active)),
    }
}

include!("part1.rs");
