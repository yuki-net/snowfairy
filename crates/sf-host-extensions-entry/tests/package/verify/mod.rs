use super::support::*;

mod errors;

#[test]
fn an_extension_package_is_verified_extracted_and_declared() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let manifest = extension_manifest(
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let package = write_package(workspace.path(), "terminal.snowfairy", &manifest, files);

    let outcome = loader()
        .install(&mut catalog, &package, true)
        .expect("signed and compatible");
    assert_eq!(
        outcome,
        InstallOutcome::Installed {
            id: id("dev.example.terminal"),
            version: ExtensionVersion::parse("0.2.0").unwrap(),
            enabled: true,
        }
    );
    assert!(outcome.is_installed());

    // 宣言は目録の状態を写す。
    let entry = catalog.get(&id("dev.example.terminal")).unwrap().clone();
    assert!(entry.state.is_installed());
    assert!(entry.state.is_enabled());
    assert!(!entry.state.is_incompatible());

    // 実体は導入済みの置き場所へ展開し、拡張データの置き場所も用意する。
    let installed = catalog
        .installed_directory(&id("dev.example.terminal"))
        .unwrap();
    assert_eq!(
        std::fs::read(installed.join("extension.wasm")).unwrap(),
        b"\0asm"
    );
    let installed_manifest: Value =
        serde_json::from_slice(&std::fs::read(installed.join(MANIFEST_NAME)).unwrap()).unwrap();
    assert_eq!(installed_manifest, manifest);
    let verified = loader()
        .load_installed(&mut catalog, &id("dev.example.terminal"))
        .unwrap();
    assert_eq!(verified.files["extension.wasm"], b"\0asm");
    assert!(
        catalog
            .data_directory(&id("dev.example.terminal"))
            .unwrap()
            .is_dir()
    );

    // 再起動しても同じ宣言を読める。
    let reopened = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    assert_eq!(reopened.entries().next().unwrap(), &entry);
}

#[test]
fn installed_package_is_rechecked_before_use() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let manifest = extension_manifest(
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    let package = write_package(
        workspace.path(),
        "terminal.snowfairy",
        &manifest,
        &[("extension.wasm", b"\0asm")],
    );
    let loader = loader();
    loader.install(&mut catalog, &package, true).unwrap();
    let directory = catalog
        .installed_directory(&id("dev.example.terminal"))
        .unwrap();
    std::fs::write(directory.join("extension.wasm"), b"tampered").unwrap();
    assert!(
        loader
            .load_installed(&mut catalog, &id("dev.example.terminal"))
            .is_err()
    );
    std::fs::write(directory.join("extension.wasm"), b"\0asm").unwrap();
    let mut tampered = manifest;
    tampered["version"] = json!("1.0.0");
    std::fs::write(
        directory.join(MANIFEST_NAME),
        serde_json::to_vec(&tampered).unwrap(),
    )
    .unwrap();
    assert!(
        loader
            .load_installed(&mut catalog, &id("dev.example.terminal"))
            .is_err()
    );
    std::fs::remove_file(directory.join(MANIFEST_NAME)).unwrap();
    assert!(
        loader
            .load_installed(&mut catalog, &id("dev.example.terminal"))
            .is_err()
    );
}

#[test]
fn installed_package_must_match_catalog_and_current_contracts() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let manifest = extension_manifest(
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    let package = write_package(
        workspace.path(),
        "terminal.snowfairy",
        &manifest,
        &[("extension.wasm", b"\0asm")],
    );
    loader().install(&mut catalog, &package, true).unwrap();
    let id = id("dev.example.terminal");
    let incompatible = ExtensionLoader::new(trusted_keys(), HostContracts::new([]));
    assert!(incompatible.load_installed(&mut catalog, &id).is_err());
    assert!(incompatible.inspect_installed(&mut catalog, &id).is_ok());

    let directory = catalog.installed_directory(&id).unwrap();
    let other = extension_manifest(
        "dev.example.other",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    std::fs::write(
        directory.join(MANIFEST_NAME),
        serde_json::to_vec(&other).unwrap(),
    )
    .unwrap();
    assert!(loader().load_installed(&mut catalog, &id).is_err());
    assert!(incompatible.inspect_installed(&mut catalog, &id).is_err());
}

#[test]
fn reinstall_restores_manifest_for_legacy_packages() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let manifest = extension_manifest(
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    let package = write_package(
        workspace.path(),
        "terminal.snowfairy",
        &manifest,
        &[("extension.wasm", b"\0asm")],
    );
    let loader = loader();
    let id = id("dev.example.terminal");
    loader.install(&mut catalog, &package, true).unwrap();
    let directory = catalog.installed_directory(&id).unwrap();
    std::fs::remove_file(directory.join(MANIFEST_NAME)).unwrap();
    assert!(loader.load_installed(&mut catalog, &id).is_err());
    loader.install(&mut catalog, &package, true).unwrap();
    assert!(loader.load_installed(&mut catalog, &id).is_ok());
}

#[test]
fn reinstalling_the_same_package_does_not_rewrite_the_catalog() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let manifest = extension_manifest(
        "dev.example.terminal",
        &[(EXTENSION_CONTRACT, &host_version(), &host_version())],
    );
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let package = write_package(workspace.path(), "terminal.snowfairy", &manifest, files);

    let loader = loader();
    loader.install(&mut catalog, &package, true).unwrap();
    let saved = std::fs::read(workspace.path().join("extensions").join("catalog.json")).unwrap();
    loader.install(&mut catalog, &package, true).unwrap();
    assert_eq!(
        std::fs::read(workspace.path().join("extensions").join("catalog.json")).unwrap(),
        saved
    );
}

#[test]
fn an_incompatible_package_is_declared_but_not_installed() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    // Host の版より新しい契約を要求する。
    let manifest = extension_manifest(
        "dev.example.future",
        &[(EXTENSION_CONTRACT, "99.0.0", "99.9.0")],
    );
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let package = write_package(workspace.path(), "future.snowfairy", &manifest, files);

    let outcome = loader()
        .install(&mut catalog, &package, true)
        .expect("署名は正しいので読み込み自体は成功する");
    assert!(!outcome.is_installed());
    assert!(matches!(
        outcome,
        InstallOutcome::Incompatible {
            ref reason,
            kept_previous: false,
            ..
        } if matches!(reason, sf_host_extensions_entry::Incompatibility::VersionOutOfRange { .. })
    ));

    // 実体は置かず、非互換として宣言する。
    let state = catalog.get(&id("dev.example.future")).unwrap().state;
    assert!(!state.is_installed());
    assert!(!state.is_enabled());
    assert!(state.is_incompatible());
    assert!(
        !catalog
            .installed_directory(&id("dev.example.future"))
            .unwrap()
            .exists(),
        "非互換の package は展開しない"
    );

    // 非互換の拡張は有効にできない。
    assert!(
        loader()
            .set_enabled(&mut catalog, &id("dev.example.future"), true)
            .unwrap()
            .is_none()
    );
    assert!(
        !catalog
            .get(&id("dev.example.future"))
            .unwrap()
            .state
            .is_enabled()
    );
}

#[test]
fn a_package_that_requires_an_unprovided_contract_is_incompatible() {
    let workspace = tempfile::tempdir().unwrap();
    let mut catalog = ExtensionCatalog::open(workspace.path().join("extensions")).unwrap();
    let manifest = extension_manifest(
        "dev.example.wasm",
        &[("snowfairy.extension.wasm", "1.0.0", "1.0.0")],
    );
    let files: &[(&str, &[u8])] = &[("extension.wasm", b"\0asm")];
    let package = write_package(workspace.path(), "wasm.snowfairy", &manifest, files);

    let outcome = loader().install(&mut catalog, &package, true).unwrap();
    assert!(matches!(
        outcome,
        InstallOutcome::Incompatible {
            reason: sf_host_extensions_entry::Incompatibility::UnprovidedContract { .. },
            ..
        }
    ));
    assert!(
        catalog
            .get(&id("dev.example.wasm"))
            .unwrap()
            .state
            .is_incompatible()
    );
}
