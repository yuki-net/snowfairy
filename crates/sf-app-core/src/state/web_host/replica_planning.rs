pub(crate) fn diff_chars(previous: &str, next: &str) -> (u64, u64, String) {
    let previous_chars: Vec<char> = previous.chars().collect();
    let next_chars: Vec<char> = next.chars().collect();
    let mut start = 0;
    while start < previous_chars.len()
        && start < next_chars.len()
        && previous_chars[start] == next_chars[start]
    {
        start += 1;
    }
    let mut tail = 0;
    while tail < previous_chars.len().saturating_sub(start)
        && tail < next_chars.len().saturating_sub(start)
        && previous_chars[previous_chars.len() - 1 - tail]
            == next_chars[next_chars.len() - 1 - tail]
    {
        tail += 1;
    }
    let end = previous_chars.len() - tail;
    let replacement: String = next_chars[start..next_chars.len() - tail].iter().collect();
    (start as u64, end as u64, replacement)
}

#[cfg(test)]
mod tests {
    use sf_protocol::workbench::{ConversationViewState, SharedDocumentView, SharedWorkspaceView};

    use crate::state::web_replica::*;

    fn replica() -> Replica {
        let entries = ["README.md", "src/main.rs"]
            .iter()
            .map(|path| FileEntry {
                path: Path::new(ROOT).join(path),
                depth: 0,
                relative_path: PathBuf::from(path),
                kind: FileEntryKind::File,
            })
            .collect();
        Replica::new(WorkspaceId::new("workspace-a"), entries, None)
    }

    fn shared_document(id: &str, path: &str) -> SharedDocumentView {
        SharedDocumentView {
            document_id: Some(DocumentId::new(id)),
            path: Some(WorkspaceRelativePath::parse(path).unwrap()),
            cursor_char: 0,
            selection_start: 0,
            selection_end: 0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            draft_content: None,
        }
    }

    fn shared_workspace(active_path: Option<&str>, active_id: Option<&str>) -> SharedWorkspaceView {
        SharedWorkspaceView {
            workspace_id: WorkspaceId::new("workspace-a"),
            open_documents: vec![
                shared_document("doc-a", "README.md"),
                shared_document("doc-b", "src/main.rs"),
            ],
            active_path: active_path.map(|path| WorkspaceRelativePath::parse(path).unwrap()),
            active_document_id: active_id.map(DocumentId::new),
        }
    }

    fn open_confirmed(replica: &mut Replica, workspace: Option<SharedWorkspaceView>) {
        replica
            .workbench
            .open(VersionedViewState {
                revision: 1,
                view: Some(ConversationViewState {
                    workspace,
                    ..Default::default()
                }),
            })
            .unwrap();
    }

    fn plan_path(plan: &PreloadPlan) -> (&Path, &str) {
        let (path, relative) = match plan {
            PreloadPlan::Active(path, relative) | PreloadPlan::Initial(path, relative) => {
                (path, relative)
            }
        };
        (path.as_path(), relative.as_str())
    }

    /// 共有タブ構成がある初回表示では active 文書だけを先読みし、他の開文書は読まない。
    #[test]
    fn preload_fetches_only_the_active_document_of_the_shared_view() {
        let mut replica = replica();
        open_confirmed(
            &mut replica,
            Some(shared_workspace(Some("src/main.rs"), None)),
        );

        let plan = preload_plan(&replica).expect("active 文書を先読みする");
        assert!(matches!(plan, PreloadPlan::Active(..)));
        assert_eq!(
            plan_path(&plan),
            (Path::new(ROOT).join("src/main.rs").as_path(), "src/main.rs")
        );
    }

    /// active_path が無ければ active_document_id に合う開文書を使う。
    #[test]
    fn preload_falls_back_to_the_active_document_id() {
        let mut replica = replica();
        open_confirmed(&mut replica, Some(shared_workspace(None, Some("doc-a"))));

        let plan = preload_plan(&replica).unwrap();
        assert_eq!(plan_path(&plan).1, "README.md");
    }

    /// 共有状態に active 文書が無ければ追加の先読みはしない（復元でタブだけ開く）。
    #[test]
    fn preload_skips_when_the_shared_view_has_no_active_document() {
        let mut replica = replica();
        open_confirmed(&mut replica, Some(shared_workspace(None, None)));

        assert_eq!(preload_plan(&replica), None);
    }

    /// 共有状態が無い場合は README.md を initial 文書として先読みする。
    #[test]
    fn preload_without_shared_view_fetches_the_readme_as_initial() {
        let replica = replica();

        let plan = preload_plan(&replica).unwrap();
        assert!(matches!(plan, PreloadPlan::Initial(..)));
        assert_eq!(plan_path(&plan).1, "README.md");
    }

    /// 共有状態も README も無い場合は先頭のファイルを initial にする。
    #[test]
    fn preload_without_shared_view_falls_back_to_the_first_file() {
        let mut replica = replica();
        replica
            .entries
            .retain(|entry| entry.relative_path != Path::new("README.md"));

        let plan = preload_plan(&replica).unwrap();
        assert!(matches!(plan, PreloadPlan::Initial(..)));
        assert_eq!(plan_path(&plan).1, "src/main.rs");
    }

    /// 読み込み済みの path は再取得しない。
    #[test]
    fn preload_skips_documents_already_in_the_replica() {
        let mut replica = replica();
        open_confirmed(
            &mut replica,
            Some(shared_workspace(Some("src/main.rs"), None)),
        );
        replica.by_path.insert(
            PathBuf::from(ROOT).join("src/main.rs"),
            DocumentId::new("web-1"),
        );

        assert_eq!(preload_plan(&replica), None);
    }

    /// Workbench が未確定なら共有状態とみなさず initial 文書を選ぶ。
    #[test]
    fn preload_without_confirmed_workbench_uses_the_initial_document() {
        let replica = replica();
        let plan = preload_plan(&replica).unwrap();
        assert!(matches!(plan, PreloadPlan::Initial(..)));
    }
}
