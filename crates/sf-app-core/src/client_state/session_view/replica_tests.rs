use super::*;
use sf_protocol::ids::WorkspaceId;
use sf_protocol::workbench::WorkspaceView;

fn view(active: &str) -> WorkspaceView {
    WorkspaceView {
        open_documents: vec![sf_protocol::workbench::WorkspaceDocumentView {
            document_id: Some(sf_protocol::ids::DocumentId::new(active)),
            ..Default::default()
        }],
        active_path: None,
        active_document_id: Some(sf_protocol::ids::DocumentId::new(active)),
    }
}

include!("replica_event_tests.rs");
