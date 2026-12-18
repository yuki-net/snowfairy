use super::*;

#[gpui::test]
fn closing_the_terminal_tab_terminates_the_session_and_detach_does_not(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    let (entity, backend) = cx.update(|cx| {
        let backend = Arc::new(Backend::default());
        let mut session = TerminalSession::new(backend.clone());
        session.start(Path::new("workspace"), 80, 24).unwrap();
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                session,
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        entity.update(cx, |feature, _| feature.auto_start = AutoStart::Finished);
        (entity, backend)
    });
    // Workspace の detach 相当。セッションは残り、PTY も終了しない。
    cx.update(|cx| {
        entity.update(cx, |feature, cx| {
            feature.set_context(
                Some("other".into()),
                ConversationId::new("task-b"),
                Vec::new(),
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update(|cx| {
        entity.update(cx, |feature, cx| {
            feature.set_context(
                Some("workspace".into()),
                ConversationId::new("task-a"),
                Vec::new(),
                cx,
            );
        });
    });
    cx.run_until_parked();
    assert_eq!(
        backend.terminated.load(Ordering::Relaxed),
        0,
        "コンテキスト切替（detach）では PTY を終了しない"
    );
    cx.update(|cx| {
        entity.update(cx, |feature, _| assert_eq!(feature.terminals.len(), 1));
    });
    // タブを閉じた操作だけがセッションを終了する。
    cx.update(|cx| {
        entity.update(cx, |feature, cx| feature.close_session(cx));
    });
    cx.run_until_parked();
    cx.update(|cx| {
        entity.update(cx, |feature, _| {
            assert!(feature.terminals.is_empty(), "閉じたタブは表示から消える");
        });
    });
    assert_eq!(
        backend.terminated.load(Ordering::Relaxed),
        1,
        "タブを閉じたら PTY も終了する"
    );
}

#[gpui::test]
fn reopening_the_tab_before_the_close_response_still_auto_starts(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext;
    let (entity, backend) = cx.update(|cx| {
        let backend = Arc::new(Backend::default());
        let mut session = TerminalSession::new(backend.clone());
        session.start(Path::new("workspace"), 80, 24).unwrap();
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                session,
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        entity.update(cx, |feature, cx| {
            feature.auto_start = AutoStart::Finished;
            feature.pending_size = Some((80, 24));
            feature.close_session(cx);
            // 終了の応答より前にタブを開き直す。
            // ここで pending_auto_start を消費しても、応答後にやり直す。
            feature.sync_tab_presence(true, cx);
            assert!(feature.tab_visible);
        });
        (entity, backend)
    });
    cx.run_until_parked();
    cx.update(|cx| {
        entity.update(cx, |feature, _| {
            assert_eq!(feature.terminals.len(), 1, "表示中のタブを空のまま残さない");
            assert_eq!(feature.auto_start, AutoStart::Finished);
        });
    });
    assert_eq!(
        backend.started_profiles.lock().unwrap().len(),
        2,
        "閉じた後に開き直したタブは既定 profile で起動し直す"
    );
}

#[gpui::test]
fn releasing_a_stale_resource_allows_the_visible_tab_to_auto_start(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext;
    let feature = cx.update(|cx| {
        let (_, backend) = feature();
        cx.new(|cx| {
            TerminalFeature::test_new(
                TerminalSession::new(backend),
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        })
    });
    cx.update(|cx| {
        feature.update(cx, |feature, _| {
            // 前の Task の Terminal を固定参照として持つ。
            feature.bind_resource(Some(sf_protocol::terminal::TerminalId::new("terminal-a")));
            feature.tab_visible = true;
            feature.auto_start = AutoStart::Finished;
            feature.pending_auto_start = false;

            feature.release_resource();

            // 参照先が消えたら、表示中のタブで改めて自動起動を判定できる。
            assert!(feature.bound_resource.is_none());
            assert_eq!(feature.auto_start, AutoStart::Idle);
            assert!(feature.pending_auto_start);

            // 2 回目以降は状態を変えない。表示中のタブの判定を勝手に戻さない。
            feature.auto_start = AutoStart::Finished;
            feature.pending_auto_start = false;
            feature.release_resource();
            assert_eq!(feature.auto_start, AutoStart::Finished);
            assert!(!feature.pending_auto_start);
        });
    });
}
