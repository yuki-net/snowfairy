use super::*;

/// 変化のない drain は snapshot を複製せず、投影が不要であることを返す。
#[test]
fn unchanged_drain_returns_no_projection() {
    let (mut sessions, backend) = feature();
    let id = sessions
        .session
        .start(Path::new("workspace"), 80, 24)
        .unwrap();
    assert!(matches!(
        sessions.drain_projection(),
        DrainProjection::Unchanged
    ));

    backend.events.lock().unwrap().insert(
        id.as_str().to_owned(),
        vec![TerminalEvent::Delta(model_delta(
            1,
            TerminalSize::new(80, 24),
            "output",
        ))],
    );
    match sessions.drain_projection() {
        DrainProjection::Changed {
            terminals, error, ..
        } => {
            assert!(error.is_none());
            assert_eq!(terminals.len(), 1);
            assert!(
                terminals[0].screen.rows[0]
                    .plain_text()
                    .starts_with("output")
            );
        }
        DrainProjection::Unchanged => panic!("delta は投影する"),
    }
    // 適用済みの delta を再度投影しない。
    assert!(matches!(
        sessions.drain_projection(),
        DrainProjection::Unchanged
    ));

    // 失敗は現在の投影に重ねて message を出すため、投影として返す。
    *backend.fail_drain_for.lock().unwrap() = Some(id.as_str().to_owned());
    match sessions.drain_projection() {
        DrainProjection::Changed {
            error: Some(error), ..
        } => assert_eq!(error, "drain failed"),
        _ => panic!("失敗は message 用に投影する"),
    }
}

/// 変化のない通知を 30 分相当繰り返しても payload を作らないことを確かめる。
///
/// 実時間は待たない。回数だけを数えるため、環境によらず同じ結果になる。
#[test]
fn idle_notifications_build_no_projection_payloads() {
    // 30 分 / 100ms = 18000 回。
    const IDLE_NOTIFICATIONS: usize = 18_000;
    let (mut sessions, _) = feature();
    sessions
        .session
        .start(Path::new("workspace"), 80, 24)
        .unwrap();
    for _ in 0..IDLE_NOTIFICATIONS {
        assert!(matches!(
            sessions.drain_projection(),
            DrainProjection::Unchanged
        ));
    }
    assert_eq!(sessions.payloads, 0, "アイドル時は snapshot を複製しない");
}
