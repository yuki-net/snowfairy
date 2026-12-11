use super::*;

// 終了操作が登録時の OS トークン経由で行われること。
#[test]
fn termination_uses_the_token_acquired_at_registration() {
    let registry =
        LocalProcessRegistry::with_interval(ProcessOrigin::Host, Duration::from_millis(25));
    let mut child = spawn_sleeper();
    let pid = child.id();
    let root_id = root(&registry, "workspace-a", pid);
    let (token, identity) = {
        let state = registry.inner.lock().unwrap();
        let root = state.roots.get(&root_id).expect("registered root");
        (Arc::clone(&root.token), root.identity)
    };
    token.terminate_tree(pid, identity).unwrap();
    assert!(wait_until(|| child.try_wait().unwrap().is_some()));
}

// 回帰: Linux では `/proc/<pid>/stat` の boot 相対 ticks を識別子に使う。
#[cfg(target_os = "linux")]
#[test]
fn identity_is_the_boot_relative_starttime_of_proc_stat() {
    let pid = std::process::id();
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).expect("/proc stat");
    let starttime: u64 = stat[stat.rfind(')').expect("comm") + 1..]
        .split_whitespace()
        .nth(19)
        .expect("starttime")
        .parse()
        .expect("starttime ticks");

    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]));
    let process = system.process(Pid::from_u32(pid)).expect("process");
    assert_eq!(identity_of(process), Some(starttime));
}

#[cfg(target_os = "linux")]
#[test]
fn starttime_ticks_are_parsed_after_a_comm_with_spaces() {
    let stat = "1234 (sleep 30) S 1 1234 1234 0 -1 4194560 100 0 0 0 0 0 0 0 20 0 1 0 98765 0 0";
    assert_eq!(parse_starttime_ticks(stat), Some(98_765));
    assert_eq!(parse_proc_stat(stat), Some((1, 98_765)));
    assert_eq!(parse_starttime_ticks("1234 (short) S 1"), None);
}

#[test]
fn registration_rejects_a_process_whose_identity_is_unknown() {
    let registry =
        LocalProcessRegistry::with_interval(ProcessOrigin::Host, Duration::from_millis(25));
    let error = registry.register(spec(u32::MAX)).unwrap_err();
    assert_eq!(error.kind(), ProcessErrorKind::Io);
    assert!(
        registry
            .snapshot(None)
            .roots
            .iter()
            .all(|root| root.pid != u32::MAX)
    );
}

#[test]
fn another_workspace_cannot_terminate_or_see_the_root() {
    let registry =
        LocalProcessRegistry::with_interval(ProcessOrigin::Host, Duration::from_millis(25));
    let mut child = spawn_sleeper();
    let root_id = root(&registry, "workspace-b", child.id());

    assert!(
        registry
            .snapshot(Some(&WorkspaceId::new("workspace-a")))
            .roots
            .iter()
            .all(|root| root.root_id != root_id)
    );
    let error = registry
        .terminate(Some(&WorkspaceId::new("workspace-a")), &root_id)
        .unwrap_err();
    assert_eq!(error.kind(), ProcessErrorKind::NotOwned);
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn host_and_desktop_roots_are_not_terminable() {
    let registry = LocalProcessRegistry::new(ProcessOrigin::Desktop);
    let snapshot = registry.snapshot(None);
    let own = snapshot
        .roots
        .iter()
        .find(|root| root.kind == ProcessKind::Desktop)
        .unwrap();
    assert!(!own.terminable);
    let error = registry.terminate(None, &own.root_id).unwrap_err();
    assert_eq!(error.kind(), ProcessErrorKind::NotOwned);
}

#[test]
fn exited_roots_are_kept_for_a_short_while_then_removed() {
    let registry = LocalProcessRegistry::with_settings(
        ProcessOrigin::Host,
        Duration::from_millis(25),
        SAMPLE_RETENTION,
        Duration::from_millis(100),
    );
    let workspace = WorkspaceId::new("workspace-a");
    let mut child = spawn_sleeper();
    let pid = child.id();
    let root_id = root(&registry, "workspace-a", pid);
    assert!(wait_until(|| registry
        .snapshot(Some(&workspace))
        .roots
        .iter()
        .any(
            |root| root.root_id == root_id && root.state == ProcessState::Running
        )));
    child.kill().unwrap();
    let _ = child.wait();
    assert!(wait_until(|| registry
        .snapshot(Some(&workspace))
        .roots
        .iter()
        .any(
            |root| root.root_id == root_id && root.state == ProcessState::Exited
        )));
    assert!(wait_until(|| registry
        .snapshot(Some(&workspace))
        .roots
        .iter()
        .all(|root| root.root_id != root_id)));
}
