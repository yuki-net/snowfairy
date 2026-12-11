use super::*;

mod storage;

fn id(value: &str) -> ExtensionPackageId {
    ExtensionPackageId::try_new(value).unwrap()
}

fn version(value: &str) -> ExtensionVersion {
    ExtensionVersion::parse(value).unwrap()
}

fn entry(name: &str, enabled: bool) -> ExtensionEntry {
    ExtensionEntry::new(
        id(name),
        version("0.1.0"),
        ExtensionState::installed(enabled),
    )
}

#[test]
fn a_missing_catalog_is_empty_and_does_not_create_files() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    assert_eq!(catalog.entries().count(), 0);
    assert!(!directory.exists());
}

#[test]
fn registering_the_same_declaration_is_idempotent() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    assert_eq!(
        catalog
            .register(entry("dev.example.terminal", true))
            .unwrap(),
        Registration::Created
    );
    let first = fs::read(directory.join(CATALOG_FILE)).unwrap();

    let mut reopened = ExtensionCatalog::open(directory.clone()).unwrap();
    assert_eq!(
        reopened
            .register(entry("dev.example.terminal", true))
            .unwrap(),
        Registration::Unchanged
    );
    assert_eq!(fs::read(directory.join(CATALOG_FILE)).unwrap(), first);
    assert_eq!(reopened.entries().count(), 1);
}

#[test]
fn declaration_changes_replace_the_entry_and_survive_reopening() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog
        .register(entry("dev.example.terminal", true))
        .unwrap();
    assert_eq!(
        catalog
            .register(entry("dev.example.terminal", false))
            .unwrap(),
        Registration::Updated
    );
    assert_eq!(
        catalog
            .register(ExtensionEntry::new(
                id("dev.example.terminal"),
                version("0.2.0"),
                ExtensionState::installed(true),
            ))
            .unwrap(),
        Registration::Updated
    );

    let entries: Vec<_> = ExtensionCatalog::open(directory)
        .unwrap()
        .entries()
        .cloned()
        .collect();
    assert_eq!(
        entries,
        vec![ExtensionEntry::new(
            id("dev.example.terminal"),
            version("0.2.0"),
            ExtensionState::installed(true),
        )]
    );
}

#[test]
fn the_saved_document_keeps_a_flat_entry_shape() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog
        .register(entry("dev.example.terminal", false))
        .unwrap();

    let saved = fs::read_to_string(directory.join(CATALOG_FILE)).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&saved).unwrap(),
        serde_json::json!({
            "schema": 3,
            "extensions": [{
                "id": "dev.example.terminal",
                "version": "0.1.0",
                "installed": true,
                "enabled": false,
                "incompatible": false,
                "bundled": false,
            }],
        })
    );
}

#[test]
fn a_bundled_declaration_survives_reopening_and_state_changes() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog
        .register(ExtensionEntry::bundled(
            id("dev.example.terminal"),
            version("0.1.0"),
            ExtensionState::installed(true),
        ))
        .unwrap();

    let reopened = ExtensionCatalog::open(directory.clone()).unwrap();
    assert!(reopened.get(&id("dev.example.terminal")).unwrap().bundled);

    // 有効状態の変更は bundled の印を引き継ぐ。
    let mut catalog = reopened;
    catalog
        .set_enabled(&id("dev.example.terminal"), false)
        .unwrap();
    let entry = catalog.get(&id("dev.example.terminal")).unwrap();
    assert!(entry.bundled);
    assert!(!entry.state.is_enabled());

    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join(CATALOG_FILE)).unwrap()).unwrap();
    assert_eq!(saved["schema"], 3);
    assert_eq!(saved["extensions"][0]["bundled"], true);
}

#[test]
fn a_version_1_catalog_is_read_as_the_current_shape() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    // `incompatible` を持たない旧 schema の目録。省略分は false として読む。
    fs::write(
            directory.join(CATALOG_FILE),
            r#"{"schema":1,"extensions":[{"id":"dev.example.terminal","version":"0.1.0","installed":true,"enabled":true}]}"#,
        )
        .unwrap();

    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    let stored = catalog.get(&id("dev.example.terminal")).unwrap().clone();
    assert_eq!(
        stored,
        ExtensionEntry::new(
            id("dev.example.terminal"),
            version("0.1.0"),
            ExtensionState::installed(true),
        )
    );

    // 書き換えると現在の schema で保存する。旧い入口は未知の schema として
    // 読み込みを拒否するため、宣言を書き換えて失うことがない。
    catalog
        .register(entry("dev.example.terminal", false))
        .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join(CATALOG_FILE)).unwrap()).unwrap();
    assert_eq!(saved["schema"], 3);
    assert_eq!(saved["extensions"][0]["bundled"], false);
}

#[test]
fn a_version_2_catalog_is_read_with_bundled_as_false() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    // `bundled` を持たない schema 2 の目録。省略分は false として読む。
    fs::write(
            directory.join(CATALOG_FILE),
            r#"{"schema":2,"extensions":[{"id":"dev.example.terminal","version":"0.1.0","installed":true,"enabled":true,"incompatible":false}]}"#,
        )
        .unwrap();

    let catalog = ExtensionCatalog::open(directory).unwrap();
    let stored = catalog.get(&id("dev.example.terminal")).unwrap();
    assert!(stored.state.is_installed());
    assert!(!stored.bundled);
}

#[test]
fn forget_removes_only_the_declaration() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog.register(entry("dev.example.one", true)).unwrap();
    let data = catalog.data_directory(&id("dev.example.one")).unwrap();
    assert!(data.is_dir());

    catalog.forget(&id("dev.example.one")).unwrap();
    assert!(catalog.entries().next().is_none());
    assert!(data.is_dir(), "拡張データは残す");
    let reopened = ExtensionCatalog::open(directory).unwrap();
    assert!(reopened.entries().next().is_none());

    // 無い宣言を取り除いても失敗しない。
    let mut catalog = reopened;
    catalog.forget(&id("dev.example.none")).unwrap();
}
