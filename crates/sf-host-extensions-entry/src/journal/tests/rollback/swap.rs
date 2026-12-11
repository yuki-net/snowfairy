use super::*;

#[test]
fn a_finished_swap_keeps_the_new_version_and_cleans_the_backup() {
    let root = tempfile::tempdir().unwrap();
    let mut catalog = catalog(root.path());
    catalog
        .register(ExtensionEntry::new(
            id("a"),
            ExtensionVersion::parse("0.2.0").unwrap(),
            ExtensionState::installed(true),
        ))
        .unwrap();
    let installed = catalog.installed_directory(&id("a")).unwrap();
    fs::create_dir_all(&installed).unwrap();
    fs::write(installed.join("f"), b"new").unwrap();
    begin_install(catalog.root(), "a", Some(entry("a", true)));
    advance(catalog.root(), &id("a"), PendingPhase::Swapped).unwrap();
    let backup = swap_path(catalog.root(), &id("a"));
    fs::create_dir_all(&backup).unwrap();
    fs::write(backup.join("f"), b"old").unwrap();

    recover(&mut catalog).unwrap();
    assert_eq!(
        catalog.get(&id("a")).unwrap().version,
        ExtensionVersion::parse("0.2.0").unwrap()
    );
    assert_eq!(
        fs::read(catalog.installed_directory(&id("a")).unwrap().join("f")).unwrap(),
        b"new"
    );
    assert!(!backup.exists());
}
