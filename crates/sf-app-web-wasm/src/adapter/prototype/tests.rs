use super::*;
use sf_protocol::document::ExternalChange;

#[test]
fn sample_files_are_listed_and_openable() {
    let backend = PrototypeBackend::new();
    let entries = backend.list_child_entries(&workspace_root(), None).unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry.relative_path == Path::new("src")
                && entry.kind == FileEntryKind::Directory)
    );
    assert!(backend.open(&workspace_root().join("README.md")).is_ok());
}

#[test]
fn edits_stay_in_memory_and_survive_save() {
    let backend = PrototypeBackend::new();
    let opened = backend.open(&workspace_root().join("README.md")).unwrap();
    let revision = opened.document.revision();
    let edited = backend.edit(&opened.id, revision, 0..0, "prefix ").unwrap();
    assert!(edited.document.content_for_save().starts_with("prefix "));
    assert!(edited.document.is_dirty());
    DocumentConnection::save(&backend, &opened.id, edited.document.revision(), None).unwrap();
    backend.close(&opened.id).unwrap();
    let reopened = backend.open(&workspace_root().join("README.md")).unwrap();
    assert!(reopened.document.content_for_save().starts_with("prefix "));
}

#[test]
fn external_change_is_reported_when_memory_file_changes() {
    let backend = PrototypeBackend::new();
    let path = workspace_root().join("notes.md");
    let opened = backend.open(&path).unwrap();
    backend
        .files
        .lock()
        .unwrap()
        .insert(path.clone(), b"changed".to_vec());
    let inspected = DocumentConnection::attach(&backend, &opened.id).unwrap();
    assert_eq!(inspected.external_change, ExternalChange::Modified);
}
