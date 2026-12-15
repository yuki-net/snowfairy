use super::*;

#[test]
fn package_and_data_live_in_separate_directories_below_the_catalog() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog
        .register(entry("dev.example.terminal", true))
        .unwrap();

    let id = id("dev.example.terminal");
    assert_eq!(
        catalog.installed_directory(&id).unwrap(),
        directory.join("installed").join("dev.example.terminal")
    );
    assert_eq!(
        catalog.data_directory(&id).unwrap(),
        directory.join("data").join("dev.example.terminal")
    );
    assert!(
        !catalog.installed_directory(&id).unwrap().exists(),
        "package の展開は読み込み段階の責務なので、目録の登録では作らない"
    );
    assert!(catalog.data_directory(&id).unwrap().is_dir());
}

#[test]
fn data_placements_stay_distinct_for_ids_that_differ_only_by_a_trailing_dot() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog.register(entry("a", true)).unwrap();

    // "a." は Windows で "a" と同じ directory を指すため、目録に入れない。
    for id in ["a.", "a..", "nul", "nul.txt"] {
        assert!(
            ExtensionPackageId::try_new(id).is_err(),
            "登録に使えない ID は {id:?}"
        );
    }

    let a = id("a");
    let data = catalog.data_directory(&a).unwrap();
    assert!(data.is_dir());
    assert_eq!(
        std::fs::read_dir(directory.join("data")).unwrap().count(),
        1,
        "衝突する ID を拒否した結果、data の下は 1 件だけになる"
    );
}

#[test]
fn a_declaration_without_a_package_keeps_only_the_data_directory() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    catalog
        .register(ExtensionEntry::new(
            id("dev.example.terminal"),
            version("0.1.0"),
            ExtensionState::unavailable(),
        ))
        .unwrap();

    let id = id("dev.example.terminal");
    assert!(!catalog.installed_directory(&id).unwrap().exists());
    assert!(catalog.data_directory(&id).unwrap().is_dir());
}

#[test]
fn a_placement_failure_leaves_the_catalog_untouched() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    // `data` を file で塞ぎ、`data/<id>/` を作れない状態にする。
    fs::write(directory.join("data"), b"not a directory").unwrap();

    let mut catalog = ExtensionCatalog::open(directory.clone()).unwrap();
    assert!(catalog.register(entry("dev.example.one", true)).is_err());
    assert!(
        !directory.join(CATALOG_FILE).exists(),
        "配置を作れない登録は目録を書かない"
    );
    assert_eq!(
        fs::read(directory.join("data")).unwrap(),
        b"not a directory"
    );
    assert_eq!(catalog.entries().count(), 0);
}

#[test]
fn a_stored_id_that_no_longer_matches_the_rules_keeps_the_catalog_readable() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    // 末尾 `.` と予約デバイス名は現在の規則では登録できないが、旧い目録には
    // 残り得る。項目だけを黙って捨てず、目録全体を読めないものとして扱う。
    for payload in [
        r#"{"schema":1,"extensions":[{"id":"a.","version":"1.0.0","installed":true,"enabled":true}]}"#,
        r#"{"schema":1,"extensions":[{"id":"nul","version":"1.0.0","installed":true,"enabled":true}]}"#,
    ] {
        fs::write(directory.join(CATALOG_FILE), payload).unwrap();
        let result = ExtensionCatalog::open(directory.clone());
        assert!(
            matches!(result, Err(ExtensionCatalogError::Invalid(_))),
            "規則に合わない ID は目録全体の読み込みエラーにする: {payload}"
        );
        assert_eq!(
            fs::read_to_string(directory.join(CATALOG_FILE)).unwrap(),
            payload,
            "読めない目録を書き換えない"
        );
    }
}

#[test]
fn a_broken_catalog_is_reported_and_never_replaced() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join(CATALOG_FILE), b"{\"schema\":1,").unwrap();

    assert!(ExtensionCatalog::open(directory.clone()).is_err());
    assert!(matches!(
        ExtensionCatalog::open(directory.clone()),
        Err(ExtensionCatalogError::Invalid(_))
    ));
    assert_eq!(
        fs::read(directory.join(CATALOG_FILE)).unwrap(),
        b"{\"schema\":1,"
    );
}

#[test]
fn a_later_schema_is_not_read_as_the_current_one() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        directory.join(CATALOG_FILE),
        br#"{"schema":4,"extensions":[]}"#,
    )
    .unwrap();

    assert!(matches!(
        ExtensionCatalog::open(directory),
        Err(ExtensionCatalogError::UnsupportedSchema(4))
    ));
}

#[test]
fn inconsistent_or_duplicate_entries_are_rejected() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    fs::create_dir_all(&directory).unwrap();
    for payload in [
        r#"{"schema":1,"extensions":[{"id":"a","version":"1","installed":false,"enabled":true}]}"#,
        r#"{"schema":1,"extensions":[
                {"id":"a","version":"1","installed":true,"enabled":true},
                {"id":"a","version":"2","installed":true,"enabled":false}
            ]}"#,
        r#"{"schema":1,"extensions":[{"id":"../escape","version":"1","installed":true,"enabled":true}]}"#,
        r#"{"schema":1,"extensions":[{"id":"a","version":"1","installed":true,"enabled":true,"extra":1}]}"#,
    ] {
        fs::write(directory.join(CATALOG_FILE), payload).unwrap();
        assert!(
            ExtensionCatalog::open(directory.clone()).is_err(),
            "must reject {payload}"
        );
    }
}

#[test]
fn enabling_reads_the_current_file_instead_of_a_stale_copy() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let mut first = ExtensionCatalog::open(directory.clone()).unwrap();
    first.register(entry("dev.example.one", true)).unwrap();

    // 別の入口が同じ目録へ宣言を足す。
    let mut second = ExtensionCatalog::open(directory.clone()).unwrap();
    second.register(entry("dev.example.two", true)).unwrap();

    // 古い写しを持つ入口の変更で、後から足した宣言を失わない。
    assert_eq!(
        first.set_enabled(&id("dev.example.one"), false).unwrap(),
        Some(Registration::Updated)
    );
    let entries: Vec<_> = ExtensionCatalog::open(directory)
        .unwrap()
        .entries()
        .map(|entry| (entry.id.as_str().to_owned(), entry.state.is_enabled()))
        .collect();
    assert_eq!(
        entries,
        vec![
            ("dev.example.one".to_owned(), false),
            ("dev.example.two".to_owned(), true),
        ]
    );
}

#[test]
fn concurrent_registrations_keep_both_declarations() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("extensions");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let run = |name: &'static str| {
        let directory = directory.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            let mut catalog = ExtensionCatalog::open(directory).unwrap();
            barrier.wait();
            catalog.register(entry(name, true)).unwrap();
        })
    };
    let first = run("dev.example.one");
    let second = run("dev.example.two");
    first.join().unwrap();
    second.join().unwrap();

    let entries: Vec<_> = ExtensionCatalog::open(directory)
        .unwrap()
        .entries()
        .map(|entry| entry.id.as_str().to_owned())
        .collect();
    assert_eq!(entries, vec!["dev.example.one", "dev.example.two"]);
}
