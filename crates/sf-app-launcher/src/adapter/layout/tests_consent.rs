use super::tests_staging::{PLATFORM, apply, keys, stage, stage_fixture, staged_fixture};
use super::*;

#[test]
fn staging_a_tampered_distribution_leaves_no_candidate() {
    let root = tempfile::tempdir().expect("temp");
    let source = tempfile::tempdir().expect("source");
    crate::adapter::manifest::fixtures::copy("distribution2", source.path());
    let package = source.path().join("lapis-0.1.0-alpha.2-windows-x86_64.zip");
    let mut bytes = std::fs::read(&package).expect("package");
    bytes[0] ^= 0xff;
    std::fs::write(&package, bytes).expect("tamper");
    assert!(
        stage_with_keys(root.path(), source.path(), &keys(), Default::default()).is_err(),
        "署名・hash が合わない package は staging へ入れない"
    );
    assert!(!staging_dir(root.path()).join("0.1.0-alpha.2").exists());
}

#[test]
fn staging_rejects_a_version_that_is_not_newer() {
    let root = tempfile::tempdir().expect("temp");
    stage_fixture(root.path(), "distribution3", Default::default()).expect("stage");
    apply(root.path(), "0.2.0", PLATFORM, &keys(), Default::default()).expect("apply");
    assert!(
        stage_fixture(root.path(), "distribution2", Default::default()).is_err(),
        "現行より古い配布物を staging に置かない"
    );
    assert_eq!(
        read_pointer(root.path()).expect("pointer"),
        Some("0.2.0".to_owned())
    );
}

#[test]
fn breaking_distributions_need_consent_to_be_staged_and_applied() {
    let root = tempfile::tempdir().expect("temp");
    stage(root.path(), "distribution", "0.1.0-alpha.1");
    apply(
        root.path(),
        "0.1.0-alpha.1",
        PLATFORM,
        &keys(),
        Default::default(),
    )
    .expect("first");

    // 同意が無ければ staging にも入れない。
    assert!(stage_fixture(root.path(), "distribution-breaking", Default::default()).is_err());
    assert!(!staging_dir(root.path()).join("0.3.0").exists());

    // 同意済みなら staging に置ける。
    let allowed = stage_fixture(
        root.path(),
        "distribution-breaking",
        crate::StageOptions {
            allow_breaking: true,
        },
    )
    .expect("stage");
    assert!(allowed.breaking);
    // launcher（同意無しの適用）は breaking を適用しない。
    assert!(apply(root.path(), "0.3.0", PLATFORM, &keys(), Default::default()).is_err());
    assert_eq!(
        read_pointer(root.path()).expect("pointer"),
        Some("0.1.0-alpha.1".to_owned())
    );
    // 同意済みの適用だけが pointer を進める。
    apply(
        root.path(),
        "0.3.0",
        PLATFORM,
        &keys(),
        crate::ApplyOptions {
            allow_breaking: true,
        },
    )
    .expect("apply");
    assert_eq!(
        read_pointer(root.path()).expect("pointer"),
        Some("0.3.0".to_owned())
    );
}

#[test]
fn staging_keeps_other_candidates_side_by_side() {
    let root = tempfile::tempdir().expect("temp");
    stage_fixture(root.path(), "distribution2", Default::default()).expect("first");
    stage_fixture(root.path(), "distribution3", Default::default()).expect("second");
    assert_eq!(
        staged_fixture(root.path(), "0.1.0-alpha.2")
            .expect("staged")
            .map(|found| found.version),
        Some("0.1.0-alpha.2".to_owned())
    );
    assert_eq!(
        staged_fixture(root.path(), "0.2.0")
            .expect("staged")
            .map(|found| found.version),
        Some("0.2.0".to_owned())
    );
}
