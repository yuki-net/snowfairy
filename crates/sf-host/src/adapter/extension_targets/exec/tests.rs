//! `exec` セッションの単体テスト。
//!
//! ローカル実行は実プロセスを起動する。拡張側は共有の [`MockTarget`] で
//! 応答を固定し、振り分けの規則だけを見る。

use sf_extension_api::v2::target::TargetStatus;

use super::*;
use crate::adapter::extension_targets::mock::MockTarget;

fn router_with_extension() -> TargetRouter {
    let (transport, _) = MockTarget::new(&[("sandbox-1", TargetStatus::Ready)]);
    let mut router = TargetRouter::new();
    router
        .attach("dev.example.sandbox", Box::new(transport))
        .unwrap();
    router
}

/// プラットフォームを問わない終了コード 0 の出力コマンド。
#[cfg(windows)]
fn trivial_command() -> (String, Vec<String>) {
    (
        "cmd".to_owned(),
        vec!["/C".to_owned(), "echo".to_owned(), "hi".to_owned()],
    )
}

#[cfg(not(windows))]
fn trivial_command() -> (String, Vec<String>) {
    ("echo".to_owned(), vec!["hi".to_owned()])
}

#[test]
fn local_exec_runs_and_reports_its_exit() {
    let root = tempfile::tempdir().unwrap();
    let (program, args) = trivial_command();
    let mut sessions = ExecSessions::new();
    let id = sessions.start_local(&program, &args, root.path()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let (bytes, next, exited) = loop {
        let mut router = TargetRouter::new();
        let (bytes, next, exited) = sessions.poll(&mut router, &id, 0, 1024).unwrap();
        if exited.is_some() {
            break (bytes, next, exited);
        }
        assert!(std::time::Instant::now() < deadline, "exec did not finish");
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    assert_eq!(exited, Some(0));
    assert!(!bytes.is_empty(), "出力を読める");
    assert_eq!(next, bytes.len() as u64);
    sessions.cancel(&mut TargetRouter::new(), &id).unwrap();
}

#[test]
fn unknown_exec_ids_are_rejected() {
    let mut sessions = ExecSessions::new();
    let mut router = TargetRouter::new();
    assert!(sessions.poll(&mut router, "x9", 0, 1024).is_err());
    assert!(sessions.cancel(&mut router, "x9").is_err());
}

#[test]
fn remote_exec_ids_do_not_collide_with_extension_ids() {
    let mut router = router_with_extension();
    // MockTarget は exec ごとに同じ "exec-1" を返す。
    let mut sessions = ExecSessions::new();
    let first = sessions
        .start_remote(
            &mut router,
            "sandbox-1".to_owned(),
            "cargo".to_owned(),
            Vec::new(),
            None,
        )
        .unwrap();
    let second = sessions
        .start_remote(
            &mut router,
            "sandbox-1".to_owned(),
            "cargo".to_owned(),
            Vec::new(),
            None,
        )
        .unwrap();
    assert_ne!(first, second, "Host が採番し直す");
    sessions.cancel(&mut router, &first).unwrap();
    sessions.cancel(&mut router, &second).unwrap();
}

#[test]
fn remote_exec_poll_returns_an_empty_offset_read_without_notifications() {
    let mut router = router_with_extension();
    let mut sessions = ExecSessions::new();
    let id = sessions
        .start_remote(
            &mut router,
            "sandbox-1".to_owned(),
            "cargo".to_owned(),
            Vec::new(),
            None,
        )
        .unwrap();
    // MockTarget は通知を積まないので、空読みになる。
    let (bytes, next, exited) = sessions.poll(&mut router, &id, 0, 1024).unwrap();
    assert!(bytes.is_empty());
    assert_eq!(next, 0);
    assert_eq!(exited, None);
    sessions.cancel(&mut router, &id).unwrap();
}

#[test]
fn paths_cannot_escape_the_target_root() {
    let root = std::path::Path::new("/workspace");
    assert!(resolve_within(root, "src/main.rs").is_ok());
    assert!(resolve_within(root, "./src/main.rs").is_ok());
    for bad in ["", "/etc/passwd", "../escape", "a/../../b"] {
        assert!(resolve_within(root, bad).is_err(), "{bad:?}");
    }
    #[cfg(windows)]
    assert!(resolve_within(root, "C:\\Windows").is_err());
}

fn wire_setup_local() -> (
    Arc<Mutex<TargetRouter>>,
    Arc<Mutex<ExecSessions>>,
    tempfile::TempDir,
    sf_protocol::wire::WorkspaceId,
) {
    let dir = tempfile::tempdir().unwrap();
    let workspace = sf_protocol::wire::WorkspaceId::try_new("workspace-1").unwrap();
    (
        Arc::new(Mutex::new(TargetRouter::new())),
        Arc::new(Mutex::new(ExecSessions::new())),
        dir,
        workspace,
    )
}

#[test]
fn wire_start_poll_and_cancel_run_locally() {
    let (targets, sessions, dir, workspace) = wire_setup_local();
    let (program, args) = trivial_command();
    let body = wire_start(
        &targets,
        &sessions,
        Some(dir.path()),
        &workspace,
        WorkspaceTargetsExecStartRequest {
            workspace_id: workspace.clone(),
            program,
            args,
            cwd: None,
        },
    );
    let ResponseBody::WorkspaceTargetsExecStart(started) = body else {
        panic!("unexpected response: {body:?}");
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let exited = loop {
        let body = wire_poll(
            &targets,
            &sessions,
            &workspace,
            WorkspaceTargetsExecPollRequest {
                workspace_id: workspace.clone(),
                exec_id: started.exec_id.clone(),
                offset: 0,
                max_bytes: 4096,
            },
        );
        let ResponseBody::WorkspaceTargetsExecPoll(polled) = body else {
            panic!("unexpected response: {body:?}");
        };
        assert_eq!(polled.exec_id, started.exec_id);
        if let Some(code) = polled.exited {
            break code;
        }
        assert!(std::time::Instant::now() < deadline, "exec did not finish");
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    assert_eq!(exited, 0);

    let body = wire_cancel(
        &targets,
        &sessions,
        &workspace,
        WorkspaceTargetsExecCancelRequest {
            workspace_id: workspace.clone(),
            exec_id: started.exec_id.clone(),
        },
    );
    assert!(matches!(body, ResponseBody::WorkspaceTargetsExecCancel(_)));
    // 二重の取り消しは拒否する。
    let body = wire_cancel(
        &targets,
        &sessions,
        &workspace,
        WorkspaceTargetsExecCancelRequest {
            workspace_id: workspace.clone(),
            exec_id: started.exec_id,
        },
    );
    assert!(matches!(body, ResponseBody::Error(_)));
}

#[test]
fn wire_start_reports_an_empty_program() {
    let (targets, sessions, dir, workspace) = wire_setup_local();
    let body = wire_start(
        &targets,
        &sessions,
        Some(dir.path()),
        &workspace,
        WorkspaceTargetsExecStartRequest {
            workspace_id: workspace.clone(),
            program: String::new(),
            args: Vec::new(),
            cwd: None,
        },
    );
    assert!(matches!(body, ResponseBody::Error(_)));
}
