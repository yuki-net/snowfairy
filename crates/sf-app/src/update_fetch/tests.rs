use super::*;

fn distribution(name: &str) -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../sf-app-launcher/tests/fixtures")
        .join(name)
}

fn verifier() -> Verifier {
    let raw = std::fs::read(distribution("keys.json")).expect("fixture registry");
    Verifier::from_registry(&raw).expect("registry")
}

#[test]
fn settings_map_to_the_three_entry_points() {
    assert_eq!(
        ManifestSource::from_setting("github", None).expect("github"),
        ManifestSource::Github {
            base: ManifestSource::GITHUB_BASE.to_owned()
        }
    );
    assert_eq!(
        ManifestSource::from_setting("local", Some("C:/releases")).expect("local"),
        ManifestSource::Folder {
            directory: PathBuf::from("C:/releases")
        }
    );
    assert_eq!(
        ManifestSource::from_setting("server", Some("https://example.invalid/snowfairy/"))
            .expect("server"),
        ManifestSource::Http {
            base: "https://example.invalid/snowfairy".to_owned()
        }
    );
    // 必要な location が無い・形式が違う場合は、黙って既定へ落とさない。
    assert!(ManifestSource::from_setting("local", None).is_err());
    assert!(ManifestSource::from_setting("server", Some("ftp://example.invalid")).is_err());
    assert!(ManifestSource::from_setting("unknown", None).is_err());
}

#[test]
fn a_folder_manifest_is_verified_and_offers_the_version() {
    let manifest = fetch_manifest(
        &ManifestSource::Folder {
            directory: distribution("distribution2"),
        },
        &verifier(),
    )
    .expect("manifest");
    assert_eq!(manifest.version, "0.1.0-alpha.2");
    assert!(!manifest.breaking);
    assert!(manifest.notes_url.contains("0.1.0-alpha.2"));
}

#[test]
fn a_folder_distribution_is_staged_after_verification() {
    let root = tempfile::tempdir().expect("temp");
    let verifier = verifier();
    let staged = fetch_and_stage(
        root.path(),
        &ManifestSource::Folder {
            directory: distribution("distribution2"),
        },
        &verifier,
        StageOptions {
            allow_breaking: false,
        },
        |_| true,
    )
    .expect("fetch")
    .expect("staged");
    assert_eq!(staged.version, "0.1.0-alpha.2");
    assert!(staged.directory.join("manifest.json").is_file());
    assert!(
        verifier
            .staged(root.path(), "0.1.0-alpha.2")
            .expect("staged")
            .is_some()
    );
    // staging へ置いただけでは pointer を動かさない。
    assert_eq!(
        verifier.current_version(root.path()).expect("pointer"),
        None
    );
}

#[test]
fn declining_the_manifest_does_not_download_or_stage() {
    let root = tempfile::tempdir().expect("temp");
    let staged = fetch_and_stage(
        root.path(),
        &ManifestSource::Folder {
            directory: distribution("distribution2"),
        },
        &verifier(),
        StageOptions {
            allow_breaking: false,
        },
        |manifest| {
            assert_eq!(manifest.version, "0.1.0-alpha.2");
            false
        },
    )
    .expect("fetch");
    assert!(staged.is_none());
    assert!(!root.path().join("staging").exists());
}

#[test]
fn a_tampered_manifest_is_rejected_before_download() {
    let directory = tempfile::tempdir().expect("temp");
    let source = distribution("distribution2");
    for entry in std::fs::read_dir(&source).expect("fixture") {
        let entry = entry.expect("entry");
        std::fs::copy(entry.path(), directory.path().join(entry.file_name())).expect("copy");
    }
    let manifest = directory.path().join("manifest.json");
    let text = std::fs::read_to_string(&manifest).expect("manifest");
    std::fs::write(
        &manifest,
        text.replace("\"breaking\": false", "\"breaking\": true"),
    )
    .expect("tamper");
    assert!(
        fetch_manifest(
            &ManifestSource::Folder {
                directory: directory.path().to_owned()
            },
            &verifier()
        )
        .is_err()
    );
}

#[test]
fn a_missing_folder_manifest_fails_without_touching_the_layout() {
    let root = tempfile::tempdir().expect("temp");
    let result = fetch_and_stage(
        root.path(),
        &ManifestSource::Folder {
            directory: root.path().join("missing"),
        },
        &verifier(),
        StageOptions {
            allow_breaking: false,
        },
        |_| true,
    );
    assert!(result.is_err());
    assert!(!root.path().join("staging").exists());
}
