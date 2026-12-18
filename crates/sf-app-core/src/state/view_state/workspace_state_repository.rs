use super::*;

pub trait WorkspaceStateRepository: Send + Sync {
    fn load(&self) -> Result<Option<WorkspaceViewState>, WorkspaceError>;
    fn save(&self, snapshot: &WorkspaceViewState) -> Result<(), WorkspaceError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_workspace_restores_under_a_different_client_root_without_losing_drafts() {
        let first_root = std::env::temp_dir().join("snowfairy-client-one");
        let second_root = std::env::temp_dir().join("snowfairy-client-two");
        let workspace = WorkspaceId::new("workspace-1");
        let file = first_root.join("src").join("画面.rs");
        let snapshot = WorkspaceViewState {
            root: Some(first_root.clone()),
            open_documents: vec![
                DocumentViewState {
                    document_id: Some(DocumentId::new("document-1")),
                    path: file.clone(),
                    cursor_char: 7,
                    selection_start: 2,
                    selection_end: 7,
                    scroll_x: 1.0,
                    scroll_y: 2.0,
                    draft_content: Some("未保存😀".into()),
                },
                DocumentViewState {
                    draft_content: Some("untitled".into()),
                    ..Default::default()
                },
            ],
            active_path: Some(file),
            active_document_id: Some(DocumentId::new("document-1")),
        };
        let shared = snapshot.to_shared(workspace.clone()).unwrap();
        assert_eq!(
            shared.open_documents[0].path.as_ref().unwrap().as_str(),
            "src/画面.rs"
        );
        assert!(shared.open_documents[1].path.is_none());
        let restored =
            WorkspaceViewState::from_shared(&shared, &workspace, second_root.clone()).unwrap();
        assert_eq!(
            restored.open_documents[0].path,
            second_root.join("src").join("画面.rs")
        );
        assert_eq!(
            restored.open_documents[0].draft_content.as_deref(),
            Some("未保存😀")
        );
        assert_eq!(
            restored.open_documents[1].draft_content.as_deref(),
            Some("untitled")
        );
        assert_eq!(
            restored.active_path,
            Some(second_root.join("src").join("画面.rs"))
        );
        assert_eq!(snapshot.root, Some(first_root));
    }

    #[test]
    fn shared_tabs_omit_local_ids_and_positions_but_keep_order_and_active_path() {
        let root = std::env::temp_dir().join("snowfairy-tabs-root");
        let file = root.join("src").join("main.rs");
        let snapshot = WorkspaceViewState {
            root: Some(root),
            open_documents: vec![
                DocumentViewState {
                    document_id: Some(DocumentId::new("document-1")),
                    path: file.clone(),
                    cursor_char: 12,
                    selection_start: 3,
                    selection_end: 12,
                    scroll_x: 4.0,
                    scroll_y: 80.0,
                    ..Default::default()
                },
                DocumentViewState {
                    document_id: Some(DocumentId::new("document-2")),
                    ..Default::default()
                },
            ],
            active_path: Some(file),
            active_document_id: Some(DocumentId::new("document-1")),
        };
        let view = snapshot.to_shared_tabs().unwrap();
        // タブの並びは保ち、Client 固有の document_id は送らない。
        assert_eq!(
            view.open_documents
                .iter()
                .map(|document| document.path.as_ref().map(|path| path.as_str()))
                .collect::<Vec<_>>(),
            vec![Some("src/main.rs"), None]
        );
        assert!(
            view.open_documents
                .iter()
                .all(|document| document.document_id.is_none())
        );
        // アクティブ文書は path で伝え、document_id は送らない。
        assert!(view.active_document_id.is_none());
        assert_eq!(
            view.active_path.as_ref().map(|path| path.as_str()),
            Some("src/main.rs")
        );
        // 位置は送らない。タブ構成とアクティブ文書だけを共有する。
        for document in &view.open_documents {
            assert_eq!(document.cursor_char, 0);
            assert_eq!(document.selection_start, 0);
            assert_eq!(document.selection_end, 0);
            assert_eq!(document.scroll_x, 0.0);
            assert_eq!(document.scroll_y, 0.0);
        }
    }

    #[test]
    fn shared_workspace_rejects_foreign_paths_and_ids_without_changing_original() {
        let root = std::env::temp_dir().join("snowfairy-shared-root");
        let snapshot = WorkspaceViewState {
            root: Some(root),
            open_documents: vec![DocumentViewState {
                path: std::env::temp_dir().join("other").join("draft.rs"),
                draft_content: Some("keep me".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let original = snapshot.clone();
        assert!(snapshot.to_shared(WorkspaceId::new("workspace-1")).is_err());
        assert_eq!(snapshot, original);
        let empty = WorkspaceViewState {
            root: Some(std::env::temp_dir().join("other")),
            ..Default::default()
        };
        let shared = empty.to_shared(WorkspaceId::new("workspace-1")).unwrap();
        assert!(
            WorkspaceViewState::from_shared(
                &shared,
                &WorkspaceId::new("workspace-2"),
                std::env::temp_dir()
            )
            .is_err()
        );
        assert!(
            WorkspaceViewState::from_shared(
                &shared,
                &WorkspaceId::new("workspace-1"),
                std::env::temp_dir().join("a").join("..").join("b"),
            )
            .is_err()
        );
    }
}
