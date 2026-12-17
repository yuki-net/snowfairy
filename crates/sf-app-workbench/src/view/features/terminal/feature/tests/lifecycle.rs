use super::*;

#[gpui::test]
fn retries_a_temporarily_unavailable_profile_catalog(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext;
    let (entity, backend) = cx.update(|cx| {
        let (_, backend) = feature();
        backend.fail_profiles.store(true, Ordering::Relaxed);
        *backend.profiles.lock().unwrap() = sf_protocol::terminal::TerminalProfiles::new(
            vec![sf_protocol::terminal::TerminalProfile::new(
                "cmd",
                "Command Prompt",
                "cmd.exe",
            )],
            Some(sf_protocol::terminal::TerminalProfileId::new("cmd")),
        );
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                TerminalSession::new(backend.clone()),
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        entity.update(cx, |feature, cx| {
            feature.default_profile = Some(sf_protocol::terminal::TerminalProfileId::new("cmd"));
            // 描画前でも、既に表示領域が分かっている状況を再現する。
            feature.pending_size = Some((80, 24));
            feature.sync_tab_presence(true, cx);
        });
        (entity, backend)
    });
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(entity.read(cx).profiles_retry);
        assert!(backend.started_profiles.lock().unwrap().is_empty());
        backend.fail_profiles.store(false, Ordering::Relaxed);
        entity.update(cx, |feature, cx| feature.note_change(cx));
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let feature = entity.read(cx);
        assert!(!feature.profiles_retry);
        assert_eq!(feature.profiles.profiles[0].id.as_str(), "cmd");
    });
    assert_eq!(
        *backend.started_profiles.lock().unwrap(),
        vec![Some(sf_protocol::terminal::TerminalProfileId::new("cmd"))]
    );
}

#[gpui::test]
fn opening_the_terminal_tab_auto_starts_the_configured_default_profile(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    let opened = cx.update(|cx| {
        let (_, backend) = feature();
        *backend.profiles.lock().unwrap() = sf_protocol::terminal::TerminalProfiles::new(
            vec![
                sf_protocol::terminal::TerminalProfile::new(
                    "powershell",
                    "PowerShell",
                    "powershell.exe",
                ),
                sf_protocol::terminal::TerminalProfile::new("cmd", "Command Prompt", "cmd.exe"),
            ],
            Some(sf_protocol::terminal::TerminalProfileId::new("powershell")),
        );
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                TerminalSession::new(backend.clone()),
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        // 設定で選ばれた既定 profile を Host 公開後に解決できるようにする。
        assert!(
            backend.started_profiles.lock().unwrap().is_empty(),
            "表示前には起動しない"
        );
        entity.update(cx, |feature, cx| {
            feature.default_profile = Some(sf_protocol::terminal::TerminalProfileId::new("cmd"));
            feature.pending_size = Some((80, 24));
            feature.load_profiles(cx);
            feature.sync_tab_presence(true, cx);
        });
        (entity, backend)
    });
    let (entity, backend) = opened;
    cx.run_until_parked();
    cx.update(|cx| {
        entity.update(cx, |feature, _| {
            assert_eq!(feature.terminals.len(), 1, "既定 profile で自動起動する");
        });
    });
    assert_eq!(
        *backend.started_profiles.lock().unwrap(),
        vec![Some(sf_protocol::terminal::TerminalProfileId::new("cmd"))],
        "設定で選んだ profile を使う"
    );

    // 表示が続くだけでは新しい shell を起動しない。
    cx.update(|cx| {
        entity.update(cx, |feature, cx| {
            feature.sync_tab_presence(true, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(backend.started_profiles.lock().unwrap().len(), 1);
}

#[gpui::test]
fn auto_start_waits_for_the_viewport_size_and_spawns_with_it(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext;
    let (entity, backend) = cx.update(|cx| {
        let (_, backend) = feature();
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                TerminalSession::new(backend.clone()),
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        entity.update(cx, |feature, cx| {
            // 初回描画前は表示領域が未確定。起動を保留する。
            feature.sync_tab_presence(true, cx);
        });
        (entity, backend)
    });
    cx.run_until_parked();
    assert!(
        backend.started_sizes.lock().unwrap().is_empty(),
        "サイズが分かるまで起動しない"
    );
    cx.update(|cx| {
        entity.update(cx, |feature, cx| {
            feature.pending_size = Some((132, 43));
            feature.ensure_auto_start(cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(
        *backend.started_sizes.lock().unwrap(),
        vec![(132, 43)],
        "表示領域のサイズで PTY を起動する"
    );
    cx.update(|cx| {
        let feature = entity.read(cx);
        assert_eq!(
            (
                feature.terminals[0].screen.size.columns,
                feature.terminals[0].screen.size.rows
            ),
            (132, 43)
        );
    });
}

#[gpui::test]
fn show_resource_on_an_already_attached_terminal_does_not_attach_again(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    let (entity, backend) = cx.update(|cx| {
        let (_, backend) = feature();
        backend.attach_succeeds.store(true, Ordering::Relaxed);
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                TerminalSession::new(backend.clone()),
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        entity.update(cx, |feature, cx| {
            feature.pending_size = Some((100, 30));
            feature.sync_tab_presence(true, cx);
        });
        (entity, backend)
    });
    cx.run_until_parked();
    cx.update(|cx| {
        entity.update(cx, |feature, cx| {
            assert_eq!(feature.terminals.len(), 1);
            assert_eq!(
                backend.attach_calls.load(Ordering::Relaxed),
                1,
                "起動時に1回だけ attach する"
            );
            let id = feature.terminals[0].id.clone();
            // 起動直後の Started は同じ Terminal を参照する。ここで再アタッチしない。
            feature.selected = None;
            feature.show_resource(id.clone(), cx);
            assert_eq!(feature.selected.as_ref(), Some(&id));
        });
    });
    assert_eq!(
        backend.attach_calls.load(Ordering::Relaxed),
        1,
        "既に手元にある Terminal へは再アタッチしない"
    );
}

#[gpui::test]
fn auto_start_falls_back_to_the_host_default_when_the_setting_is_unknown(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    let (entity, backend) = cx.update(|cx| {
        let (_, backend) = feature();
        *backend.profiles.lock().unwrap() = sf_protocol::terminal::TerminalProfiles::new(
            vec![sf_protocol::terminal::TerminalProfile::new(
                "powershell",
                "PowerShell",
                "powershell.exe",
            )],
            Some(sf_protocol::terminal::TerminalProfileId::new("powershell")),
        );
        let entity = cx.new(|cx| {
            TerminalFeature::test_new(
                TerminalSession::new(backend.clone()),
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        entity.update(cx, |feature, cx| {
            feature.default_profile =
                Some(sf_protocol::terminal::TerminalProfileId::new("removed"));
            feature.pending_size = Some((80, 24));
            feature.load_profiles(cx);
            feature.sync_tab_presence(true, cx);
        });
        (entity, backend)
    });
    cx.run_until_parked();
    assert_eq!(
        *backend.started_profiles.lock().unwrap(),
        vec![None],
        "存在しない profile は Host 既定へ倒す"
    );
    cx.update(|cx| {
        entity.update(cx, |feature, _| assert_eq!(feature.terminals.len(), 1));
    });
}

#[gpui::test]
fn two_tab_instances_own_independent_sessions_and_closing_one_keeps_the_other(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext;
    // 同じ backend を共有しても、タブごとの実体は別の Session を持つ。
    let (first, second, backend) = cx.update(|cx| {
        let backend = Arc::new(Backend::default());
        let mut first_session = TerminalSession::new(backend.clone());
        first_session.start(Path::new("workspace"), 80, 24).unwrap();
        let mut second_session = TerminalSession::new(backend.clone());
        second_session
            .start(Path::new("workspace"), 80, 24)
            .unwrap();
        let first = cx.new(|cx| {
            TerminalFeature::test_new(
                first_session,
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        let second = cx.new(|cx| {
            TerminalFeature::test_new(
                second_session,
                Some("workspace".into()),
                ConversationId::new("task-a"),
                cx,
            )
        });
        for feature in [&first, &second] {
            feature.update(cx, |feature, _| feature.auto_start = AutoStart::Finished);
        }
        (first, second, backend)
    });
    // 2つのタブは別々の Terminal を表示する。
    let ids = cx.update(|cx| {
        (
            first.read(cx).terminals[0].id.clone(),
            second.read(cx).terminals[0].id.clone(),
        )
    });
    assert_ne!(ids.0, ids.1, "タブごとに独立したセッション");

    // 片方のタブを閉じても、もう片方の PTY は終了しない。
    cx.update(|cx| second.update(cx, |feature, cx| feature.close_session(cx)));
    cx.run_until_parked();
    assert_eq!(
        backend.terminated.load(Ordering::Relaxed),
        1,
        "閉じたタブの PTY だけを終了する"
    );
    cx.update(|cx| {
        assert!(!first.read(cx).terminals.is_empty(), "他のタブは残る");
        assert!(second.read(cx).terminals.is_empty());
    });
}

include!("tab_close_tests.rs");
