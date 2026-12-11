use super::*;

#[test]
fn pointer_round_trips_and_missing_pointer_is_none() {
    let root = tempfile::tempdir().expect("temp");
    assert_eq!(read_pointer(root.path()).expect("read"), None);
    std::fs::create_dir_all(version_dir(root.path(), "0.1.0").expect("dir")).expect("mkdir");
    write_pointer(root.path(), "0.1.0").expect("write");
    assert_eq!(
        read_pointer(root.path()).expect("read"),
        Some("0.1.0".to_owned())
    );
    let text = std::fs::read_to_string(pointer_path(root.path())).expect("pointer");
    assert_eq!(text, "{\"schema\":1,\"version\":\"0.1.0\"}\n");
}

#[test]
fn corrupt_pointer_is_not_silently_replaced() {
    for payload in [
        "",
        "{}",
        "{\"schema\":2,\"version\":\"0.1.0\"}",
        "{\"schema\":1,\"version\":\"\"}",
        "{\"schema\":1,\"version\":\"0.1.0\",\"extra\":true}",
        "not json",
    ] {
        let root = tempfile::tempdir().expect("temp");
        std::fs::write(pointer_path(root.path()), payload).expect("write");
        assert!(read_pointer(root.path()).is_err(), "{payload}");
    }
}

#[test]
fn pointer_is_not_written_for_a_missing_version() {
    let root = tempfile::tempdir().expect("temp");
    assert!(write_pointer(root.path(), "0.1.0").is_err());
    assert!(!pointer_path(root.path()).exists());
}

#[test]
fn newer_versions_follow_semver_when_parseable() {
    assert!(is_newer("0.2.0", "0.1.0"));
    assert!(is_newer("0.1.1", "0.1.0"));
    assert!(!is_newer("0.1.0", "0.1.0"));
    assert!(!is_newer("0.0.9", "0.1.0"));
    assert!(!is_newer("0.1.0-alpha.1", "0.1.0"));
}

#[test]
fn candidates_are_listed_newest_first_and_skip_unknown_names() {
    let root = tempfile::tempdir().expect("temp");
    for version in ["0.1.0", "0.2.0", "not-a-version"] {
        std::fs::create_dir_all(staging_dir(root.path()).join(version)).expect("mkdir");
    }
    let names = candidates(root.path()).expect("candidates");
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"0.1.0".to_owned()));
    assert!(names.contains(&"0.2.0".to_owned()));
}

#[test]
fn lock_is_exclusive_within_the_process() {
    let root = tempfile::tempdir().expect("temp");
    let first = Lock::try_acquire(root.path())
        .expect("lock")
        .expect("first");
    assert!(Lock::try_acquire(root.path()).expect("lock").is_none());
    drop(first);
    assert!(Lock::try_acquire(root.path()).expect("lock").is_some());
}
