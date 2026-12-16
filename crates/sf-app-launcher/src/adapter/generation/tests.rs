use super::*;

#[test]
fn a_missing_pointer_starts_at_the_first_generation() {
    let root = tempfile::tempdir().expect("temp");
    assert_eq!(read_generation(root.path()).expect("read"), 1);
    assert!(!data_dir(root.path()).exists());
}

#[test]
fn preparing_a_generation_places_it_side_by_side_without_moving_the_pointer() {
    let root = tempfile::tempdir().expect("temp");
    let first = generation_dir(root.path(), 1);
    std::fs::create_dir_all(&first).expect("mkdir");
    std::fs::write(first.join("db"), "old").expect("data");
    let second = prepare_generation(root.path()).expect("prepare");
    assert_eq!(second, 2);
    // 準備しただけでは現在世代を進めない。適用されなかった候補が利用者の data を
    // 別世代へ移さないため。
    assert_eq!(read_generation(root.path()).expect("read"), 1);
    assert!(generation_dir(root.path(), 2).is_dir());
    assert_eq!(
        std::fs::read_to_string(first.join("db")).expect("old data"),
        "old",
        "旧世代は削除しない"
    );
}

#[test]
fn activating_a_generation_advances_the_pointer_only_for_the_consented_version() {
    let root = tempfile::tempdir().expect("temp");
    std::fs::create_dir_all(generation_dir(root.path(), 1)).expect("mkdir");
    std::fs::create_dir_all(generation_dir(root.path(), 2)).expect("mkdir");
    write_generation(root.path(), 1).expect("pointer");
    record_consent(root.path(), "0.3.0", 2).expect("consent");
    // 同意しただけでは pointer を進めない。
    assert_eq!(read_generation(root.path()).expect("read"), 1);
    assert_eq!(
        consented_generation(root.path(), "0.3.0").expect("consent"),
        Some(2)
    );

    assert_eq!(
        activate_generation(root.path(), "0.3.0").expect("activate"),
        Some(2)
    );
    assert_eq!(read_generation(root.path()).expect("read"), 2);
    assert_eq!(generation_for(root.path(), "0.3.0").expect("read"), Some(2));
    // 切り替え後は同意記録を残さない。
    assert_eq!(
        consented_generation(root.path(), "0.3.0").expect("consent"),
        None
    );
}

#[test]
fn a_version_without_consent_does_not_advance_the_generation() {
    let root = tempfile::tempdir().expect("temp");
    std::fs::create_dir_all(generation_dir(root.path(), 1)).expect("mkdir");
    write_generation(root.path(), 1).expect("pointer");
    assert_eq!(
        activate_generation(root.path(), "0.9.0").expect("activate"),
        None
    );
    assert_eq!(read_generation(root.path()).expect("read"), 1);
}

/// 記録の排他は root ごとに独立し、保持中は別の更新が同じ root で待つ。
#[test]
fn generation_records_are_guarded_by_a_root_lock() {
    let first = tempfile::tempdir().expect("temp");
    let second = tempfile::tempdir().expect("temp");
    let held = record_lock(first.path()).expect("lock");

    // 別の root は独立して取得できる。
    assert!(record_lock(second.path()).is_ok());

    // 同じ root の 2 つ目は、解放されるまで待つ。
    let root_path = first.path().to_owned();
    let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let observed = started.clone();
    let waiter = std::thread::spawn(move || {
        let _lock = record_lock(&root_path).expect("lock after release");
        observed.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        !started.load(std::sync::atomic::Ordering::SeqCst),
        "保持中は同じ root の記録を進めない"
    );
    drop(held);
    waiter.join().expect("join");
    assert!(started.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn concurrent_record_keeps_every_version() {
    let root = tempfile::tempdir().expect("temp");
    let root_path = root.path().to_owned();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let results = std::thread::scope(|scope| {
        let handles = ["0.1.0", "0.3.0"].map(|version| {
            let root = root_path.clone();
            let barrier = barrier.clone();
            scope.spawn(move || {
                barrier.wait();
                record_generation(&root, version, 1)
            })
        });
        handles.map(|handle| handle.join().expect("join"))
    });
    // 排他により、どちらも失われない（片方が待つ場合も含めて全件残る）。
    assert!(results.iter().all(|result| result.is_ok()), "{results:?}");
    assert_eq!(generation_for(&root_path, "0.1.0").expect("read"), Some(1));
    assert_eq!(generation_for(&root_path, "0.3.0").expect("read"), Some(1));
}

#[test]
fn preparing_uses_the_highest_existing_generation() {
    let root = tempfile::tempdir().expect("temp");
    std::fs::create_dir_all(generation_dir(root.path(), 5)).expect("mkdir");
    assert_eq!(prepare_generation(root.path()).expect("prepare"), 6);
}

#[test]
fn a_version_keeps_the_generation_it_recorded() {
    let root = tempfile::tempdir().expect("temp");
    std::fs::create_dir_all(generation_dir(root.path(), 1)).expect("mkdir");
    write_generation(root.path(), 1).expect("pointer");
    record_generation(root.path(), "0.1.0", 1).expect("record");
    prepare_generation(root.path()).expect("prepare");
    record_generation(root.path(), "0.3.0", 2).expect("record");
    assert_eq!(generation_for(root.path(), "0.1.0").expect("read"), Some(1));
    assert_eq!(generation_for(root.path(), "0.3.0").expect("read"), Some(2));
    assert_eq!(generation_for(root.path(), "0.9.0").expect("read"), None);
    // 記録は現在世代の pointer とは独立に残る。
    assert_eq!(read_generation(root.path()).expect("read"), 1);
}

#[test]
fn corrupt_generation_pointers_are_rejected() {
    let root = tempfile::tempdir().expect("temp");
    std::fs::create_dir_all(data_dir(root.path())).expect("mkdir");
    for payload in [
        "",
        "{}",
        "{\"schema\":2,\"generation\":1}",
        "{\"schema\":1,\"generation\":0}",
        "{\"schema\":1,\"generation\":1,\"version\":\"x\"}",
        "not json",
    ] {
        std::fs::write(data_dir(root.path()).join(GENERATION_POINTER), payload).expect("write");
        assert!(read_generation(root.path()).is_err(), "{payload}");
    }
}

#[test]
fn credentials_live_outside_the_data_generation() {
    let root = tempfile::tempdir().expect("temp");
    assert_eq!(
        credentials_dir(root.path()),
        root.path().join("credentials")
    );
    assert!(
        !credentials_dir(root.path()).starts_with(data_dir(root.path())),
        "credential を世代の内側に置かない"
    );
}

#[test]
fn a_generation_without_a_directory_is_not_pointed_at() {
    let root = tempfile::tempdir().expect("temp");
    assert!(write_generation(root.path(), 4).is_err());
}
