use super::*;

#[test]
fn native_save_as_moves_the_resource_across_workspaces_without_resetting_history() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let first = host.documents();
    let second = host.documents();
    let original = first.create(Some(source.path())).unwrap();
    let old_view = second.attach(&original.id).unwrap();
    let edited = first
        .edit(&original.id, original.document.revision(), 0..0, "moved😀")
        .unwrap();
    let path = destination.path().join("moved.md");
    let saved = first
        .save(&original.id, edited.document.revision(), Some(path.clone()))
        .unwrap();
    assert_eq!(saved.id, original.id);
    assert_eq!(saved.document.revision(), edited.document.revision());
    assert!(saved.can_undo);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "moved😀");
    let recovered = second.attach(&old_view.id).unwrap();
    assert_eq!(recovered.id, saved.id);
    assert_eq!(recovered.document.path(), saved.document.path());
    assert_eq!(first.open(&path).unwrap().id, saved.id);
    let undone = second
        .history(&original.id, saved.document.revision(), true)
        .unwrap();
    assert_eq!(undone.document.content_for_save(), "");
    assert!(undone.document.is_dirty());
    assert!(undone.can_redo);
}

#[test]
fn closing_one_window_detaches_only_its_lease_and_preserves_shared_dirty_edits() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("shared.md");
    std::fs::write(&path, "base").unwrap();
    let host = BackendHost::start().unwrap();
    let first = host.documents();
    let second = first.fork();
    let opened = first.open(&path).unwrap();
    let another = second.open(&path).unwrap();
    assert_eq!(opened.id, another.id);
    let dirty = first
        .edit(&opened.id, opened.document.revision(), 0..4, "dirty")
        .unwrap();
    first.close(&opened.id).unwrap();
    let attached = second.attach(&another.id).unwrap();
    assert_eq!(attached.document.content_for_save(), "dirty");
    let edited = second
        .edit(&another.id, dirty.document.revision(), 0..5, "other window")
        .unwrap();
    second.close(&another.id).unwrap();
    drop(first);
    drop(second);
    let reopened = host.documents().open(&path).unwrap();
    assert_eq!(reopened.id, opened.id);
    assert_eq!(reopened.document.revision(), edited.document.revision());
    assert_eq!(reopened.document.content_for_save(), "other window");
    assert!(reopened.document.is_dirty());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "base");
}

#[test]
fn same_workspace_path_aliases_reuse_one_canonical_document() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("Shared.md");
    std::fs::write(&path, "base").unwrap();
    let host = BackendHost::start().unwrap();
    let client = host.connect(root.path()).unwrap();
    let open = |path: &str| match client
        .request(RequestBody::DocumentOpen(
            sf_protocol::wire::DocumentOpenRequest {
                workspace_id: client.workspace_id().clone(),
                path: sf_protocol::wire::WorkspaceRelativePath::parse(path).unwrap(),
            },
        ))
        .unwrap()
    {
        ResponseBody::DocumentOpen(response) => response.document,
        response => panic!("unexpected response: {response:?}"),
    };
    let original = open("Shared.md");
    #[cfg(windows)]
    assert_eq!(open("shared.md").document_id, original.document_id);
    let alias = root.path().join("alias.md");
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&path, &alias).is_ok();
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&path, &alias).is_ok();
    #[cfg(not(any(windows, unix)))]
    let linked = false;
    if linked {
        let aliased = open("alias.md");
        assert_eq!(aliased.document_id, original.document_id);
        assert_eq!(aliased.path, original.path);
    }
}
