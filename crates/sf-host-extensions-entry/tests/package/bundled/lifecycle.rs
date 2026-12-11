use super::*;

#[test]
fn a_bundled_manifest_marks_bundled_policy_installs_only() {
    let root = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(root.path().join("extensions")).unwrap();
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let version = host_version();
    let requires = &[(EXTENSION_CONTRACT, version.as_str(), version.as_str())];
    let manifest = signed_manifest("extension", "dev.example.bundled", requires, files, |m| {
        m["bundled"] = json!(true);
    });
    let package = write_package(root.path(), "bundled.snowfairy", &manifest, files);
    let loader = loader();
    let id = id("dev.example.bundled");

    // 同梱経路の導入では目録の宣言が bundled になり、manifest からも読める。
    assert!(
        loader
            .install_or_upgrade_bundled(&mut catalog, &package, true)
            .unwrap()
            .is_some()
    );
    assert!(catalog.get(&id).unwrap().bundled);
    assert!(
        loader
            .load_installed(&mut catalog, &id)
            .unwrap()
            .manifest
            .bundled
    );
    // 目録を読み直しても印は保たれる。
    let reopened = ExtensionCatalog::open(root.path().join("extensions")).unwrap();
    assert!(reopened.get(&id).unwrap().bundled);

    // 同じ package の明示的な導入では bundled にならない。
    let mut other = ExtensionCatalog::open(root.path().join("other")).unwrap();
    assert!(
        loader
            .install(&mut other, &package, true)
            .unwrap()
            .is_installed()
    );
    assert!(!other.get(&id).unwrap().bundled);

    // 有効化の変更では印は変わらない。
    let mut catalog = reopened;
    loader.set_enabled(&mut catalog, &id, false).unwrap();
    assert!(catalog.get(&id).unwrap().bundled);
    // 同梱拡張の取り外しは拒否され、印も導入状態も実体も変わらない (#463)。
    let error = loader
        .remove(&mut catalog, &id)
        .expect_err("同梱拡張は取り除けない");
    assert!(matches!(&error, PackageError::Bundled(entry) if *entry == id));
    assert_eq!(
        error.code(),
        Some(sf_host_extensions_entry::BUNDLED_EXTENSION)
    );
    let entry = catalog.get(&id).unwrap();
    assert!(entry.bundled && entry.state.is_installed());
    assert!(
        catalog
            .installed_directory(&id)
            .unwrap()
            .join("extension.wasm")
            .is_file()
    );
    assert!(
        !root.path().join("extensions").join("journal.json").exists(),
        "拒否では journal を残さない"
    );
}

#[test]
fn removing_a_bundled_extension_is_refused_while_a_normal_extension_still_removes() {
    let root = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(root.path().join("extensions")).unwrap();
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let version = host_version();
    let requires = &[(EXTENSION_CONTRACT, version.as_str(), version.as_str())];
    let bundled_manifest =
        signed_manifest("extension", "dev.example.bundled", requires, files, |m| {
            m["bundled"] = json!(true);
        });
    let bundled_package = write_package(root.path(), "bundled.snowfairy", &bundled_manifest, files);
    let plain_manifest = signed_manifest("extension", "dev.example.plain", requires, files, |_| {});
    let plain_package = write_package(root.path(), "plain.snowfairy", &plain_manifest, files);
    let loader = loader();
    assert!(
        loader
            .install_or_upgrade_bundled(&mut catalog, &bundled_package, true)
            .unwrap()
            .is_some()
    );
    assert!(
        loader
            .install(&mut catalog, &plain_package, true)
            .unwrap()
            .is_installed()
    );
    let bundled_id = id("dev.example.bundled");
    let plain_id = id("dev.example.plain");
    assert!(catalog.get(&bundled_id).unwrap().bundled);
    assert!(!catalog.get(&plain_id).unwrap().bundled);

    // 同梱拡張の取り外しは BUNDLED_EXTENSION で拒否され、目録も実体も変わらない。
    let error = loader
        .remove(&mut catalog, &bundled_id)
        .expect_err("同梱拡張は取り除けない");
    assert!(matches!(&error, PackageError::Bundled(entry) if *entry == bundled_id));
    assert_eq!(
        error.code(),
        Some(sf_host_extensions_entry::BUNDLED_EXTENSION)
    );
    assert!(
        error
            .to_string()
            .contains(sf_host_extensions_entry::BUNDLED_EXTENSION)
    );
    let entry = catalog.get(&bundled_id).unwrap();
    assert!(entry.bundled && entry.state.is_installed());
    assert!(
        catalog
            .installed_directory(&bundled_id)
            .unwrap()
            .join("extension.wasm")
            .is_file(),
        "拒否で実体を失わない"
    );
    assert!(!root.path().join("extensions").join("journal.json").exists());

    // 同梱でない拡張の取り外しはこれまでどおり動く。
    loader.remove(&mut catalog, &plain_id).unwrap();
    let entry = catalog.get(&plain_id).unwrap();
    assert!(!entry.state.is_installed());
    assert!(!entry.bundled);
    assert!(!catalog.installed_directory(&plain_id).unwrap().exists());
}

#[test]
fn a_manifest_without_bundled_defaults_to_false_and_a_non_bool_bundled_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(root.path().join("extensions")).unwrap();
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let version = host_version();
    let requires = &[(EXTENSION_CONTRACT, version.as_str(), version.as_str())];
    let loader = loader();

    // bundled を宣言しない manifest は false として読む。
    let manifest = signed_manifest("extension", "dev.example.plain", requires, files, |_| {});
    let package = write_package(root.path(), "plain.snowfairy", &manifest, files);
    assert!(
        loader
            .install_or_upgrade_bundled(&mut catalog, &package, true)
            .unwrap()
            .is_some()
    );
    let plain = id("dev.example.plain");
    assert!(!catalog.get(&plain).unwrap().bundled);
    assert!(
        !loader
            .load_installed(&mut catalog, &plain)
            .unwrap()
            .manifest
            .bundled
    );

    // bool でない bundled は署名が正しくても拒否する。
    let bad = signed_manifest("extension", "dev.example.bad", requires, files, |m| {
        m["bundled"] = json!("yes");
    });
    let bad_path = write_package(root.path(), "bad.snowfairy", &bad, files);
    assert!(loader.install(&mut catalog, &bad_path, true).is_err());
    assert!(catalog.get(&id("dev.example.bad")).is_none());
}
