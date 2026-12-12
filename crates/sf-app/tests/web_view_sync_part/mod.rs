use super::*;

#[test]
fn web_client_resyncs_from_a_snapshot_after_missing_a_delta() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    std::fs::write(root.join("a.rs"), "fn a() {}").unwrap();
    std::fs::write(root.join("b.rs"), "fn b() {}").unwrap();
    let host = BackendHost::start().unwrap();
    let mut web = Client::new(&host);
    let mut other = Client::new(&host);
    web.editor.open_workspace(root.clone()).unwrap();
    other.editor.open_workspace(root.clone()).unwrap();
    web.subscribe();
    other.subscribe();
    web.editor.open_path(root.join("a.rs")).unwrap();
    web.publish();
    wait_until(|| {
        other.apply_pending();
        other.tabs().len() == 1
    });

    // Web が delta を取りこぼした状態を作り、snapshot で戻す。
    other.editor.open_path(root.join("b.rs")).unwrap();
    other.publish();
    // 取りこぼしを表現するため、Web は event を読まずに snapshot を取り直す。
    web.events = None;
    web.subscribe();
    web.apply_pending();
    assert_eq!(web.tabs(), ["a.rs", "b.rs"]);
}

#[test]
fn closed_workspace_stops_receiving_shared_changes() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    std::fs::write(root.join("a.rs"), "fn a() {}").unwrap();
    std::fs::write(root.join("b.rs"), "fn b() {}").unwrap();
    let host = BackendHost::start().unwrap();
    let mut web = Client::new(&host);
    // 書き手は購読しない。参加者が Web だけの状態を作り、解除の効果を観測する。
    let mut other = Client::new(&host);
    web.editor.open_workspace(root.clone()).unwrap();
    other.editor.open_workspace(root.clone()).unwrap();
    web.subscribe();
    web.editor.open_path(root.join("a.rs")).unwrap();
    web.publish();
    // 参加者がいる間は、他の Client の更新が view の delta として届く。
    web.drain_events(std::time::Duration::from_millis(100));
    other.editor.open_path(root.join("b.rs")).unwrap();
    other.publish_directly();
    assert_eq!(
        web.drain_view_events(std::time::Duration::from_millis(300)),
        1,
        "参加中は view の delta が届く"
    );

    // Web は Workspace を閉じ、購読を解除する。
    web.unsubscribe();
    web.replica.reset();
    web.drain_events(std::time::Duration::from_millis(100));
    web.editor.close_workspace().unwrap();

    // 参加者がいなくなったので、Host は以降の view を配信しない。
    other.editor.open_path(root.join("a.rs")).unwrap();
    other.publish_directly();
    assert_eq!(
        web.drain_view_events(std::time::Duration::from_millis(300)),
        0,
        "購読解除した Session へ view の delta が届きました"
    );
    web.apply_pending();
    assert!(
        web.editor.tabs().is_empty(),
        "閉じた側が共有状態を適用しました"
    );
    assert!(web.replica.watch().is_stale());
}
