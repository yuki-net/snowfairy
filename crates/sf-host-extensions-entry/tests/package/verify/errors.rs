use super::*;

#[test]
fn an_incompatible_upgrade_keeps_the_installed_version() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let loader = loader();
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let supported = extension_manifest(
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    let package = write_package(workspace.path(), "supported.snowfairy", &supported, files);
    loader.install(&mut catalog, &package, true).unwrap();

    // 動いている版の上へ、非互換の版を入れようとする。
    let future = signed_manifest(
        "extension",
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, "99.0.0", "99.9.0")],
        files,
        |manifest| manifest["version"] = json!("9.0.0"),
    );
    let package = write_package(workspace.path(), "future.snowfairy", &future, files);
    let outcome = loader.install(&mut catalog, &package, true).unwrap();
    assert!(matches!(
        outcome,
        InstallOutcome::Incompatible {
            kept_previous: true,
            ..
        }
    ));

    // 動いている版の宣言と実体はそのまま残る。
    let entry = catalog.get(&id("dev.example.terminal")).unwrap();
    assert!(entry.state.is_installed());
    assert!(entry.state.is_enabled());
    assert!(!entry.state.is_incompatible());
    assert_eq!(entry.version, ExtensionVersion::parse("0.2.0").unwrap());
    assert_eq!(
        std::fs::read(
            catalog
                .installed_directory(&id("dev.example.terminal"))
                .unwrap()
                .join("extension.wasm")
        )
        .unwrap(),
        b"\0asm"
    );
}

#[test]
fn a_package_with_an_invalid_signature_is_not_installed_and_not_declared() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    // 署名の後に manifest を書き換え、宣言と署名を食い違わせる。
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let mut manifest = extension_manifest(
        "dev.example.tampered",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    manifest["version"] = json!("9.9.9");
    let package = write_package(workspace.path(), "tampered.snowfairy", &manifest, files);

    let error = loader()
        .install(&mut catalog, &package, true)
        .expect_err("署名が一致しない package は読み込まない");
    assert!(matches!(error, PackageError::Signature(_)), "{error:?}");
    assert_eq!(
        catalog.entries().count(),
        0,
        "署名が不正な package は id も信頼できないため目録に載せない"
    );
    assert!(
        !catalog
            .installed_directory(&id("dev.example.tampered"))
            .unwrap()
            .exists()
    );
}

#[test]
fn a_package_signed_with_an_untrusted_key_is_rejected() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let manifest = signed_manifest(
        "extension",
        "dev.example.untrusted",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
        files,
        |manifest| manifest["key_id"] = json!("not-a-trusted-key"),
    );
    let package = write_package(workspace.path(), "untrusted.snowfairy", &manifest, files);

    let error = loader().install(&mut catalog, &package, true).unwrap_err();
    assert!(matches!(error, PackageError::Signature(_)), "{error:?}");
    assert_eq!(catalog.entries().count(), 0);
}

#[test]
fn a_tampered_file_is_rejected_by_the_sha256_check() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let declared: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let manifest = extension_manifest(
        "dev.example.tampered_file",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    // manifest は元の bytes を宣言したまま、zip には別の内容を入れる。
    let actual: &[(&str, &[u8])] = &[("extension.wasm", b"not wasm")];
    let package = write_package(
        workspace.path(),
        "tampered-file.snowfairy",
        &manifest,
        actual,
    );
    assert_ne!(declared[0].1, actual[0].1);

    let error = loader().install(&mut catalog, &package, true).unwrap_err();
    assert!(matches!(error, PackageError::Malformed(_)), "{error:?}");
    assert_eq!(catalog.entries().count(), 0);
}
