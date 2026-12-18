use super::*;

impl ProcessConnection for UnavailableConnection {
    fn snapshot(&self, _: &WorkspaceId) -> Result<ProcessSnapshot, ProcessError> {
        Err(ProcessError::new(
            ProcessErrorKind::NotOwned,
            "process registry is unavailable for this connection",
        ))
    }

    fn terminate(&self, _: &WorkspaceId, _: &ProcessRootId) -> Result<(), ProcessError> {
        Err(ProcessError::new(
            ProcessErrorKind::NotOwned,
            "process registry is unavailable for this connection",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_protocol::process::{
        ProcessKind, ProcessOwner, ProcessRegistry, ProcessRoot, ProcessRootSpec, ProcessState,
    };

    struct HostFixture {
        snapshot: ProcessSnapshot,
        terminated: std::sync::Mutex<Vec<ProcessRootId>>,
        fail: std::sync::atomic::AtomicBool,
    }

    impl ProcessConnection for HostFixture {
        fn snapshot(&self, _: &WorkspaceId) -> Result<ProcessSnapshot, ProcessError> {
            if self.fail.load(std::sync::atomic::Ordering::Acquire) {
                return Err(ProcessError::new(ProcessErrorKind::Io, "host unavailable"));
            }
            Ok(self.snapshot.clone())
        }

        fn terminate(&self, _: &WorkspaceId, root_id: &ProcessRootId) -> Result<(), ProcessError> {
            self.terminated.lock().unwrap().push(root_id.clone());
            Ok(())
        }
    }

    struct LocalFixture {
        snapshot: ProcessSnapshot,
        terminated: std::sync::Mutex<Vec<ProcessRootId>>,
    }

    impl ProcessRegistry for LocalFixture {
        fn origin(&self) -> ProcessOrigin {
            ProcessOrigin::Desktop
        }

        fn register(&self, _: ProcessRootSpec) -> Result<ProcessRootId, ProcessError> {
            Err(ProcessError::new(ProcessErrorKind::Io, "unused"))
        }

        fn unregister(&self, _: &ProcessRootId) {}

        fn snapshot(&self, _: Option<&WorkspaceId>) -> ProcessSnapshot {
            self.snapshot.clone()
        }

        fn terminate(
            &self,
            _: Option<&WorkspaceId>,
            root_id: &ProcessRootId,
        ) -> Result<(), ProcessError> {
            self.terminated.lock().unwrap().push(root_id.clone());
            Ok(())
        }
    }

    fn root(origin: ProcessOrigin, pid: u32, kind: ProcessKind) -> ProcessRoot {
        ProcessRoot {
            root_id: ProcessRootId::try_new(format!("process-{pid}")).unwrap(),
            origin,
            kind,
            owner: ProcessOwner::new(kind, None),
            pid,
            label: "test".into(),
            started_at_ms: 1,
            state: ProcessState::Running,
            cpu_centipercent: 0,
            memory_bytes: 0,
            samples: Vec::new(),
            nodes: Vec::new(),
            terminable: true,
        }
    }

    #[test]
    fn host_and_desktop_values_are_merged_without_crossing_origins() {
        let workspace = WorkspaceId::new("workspace-1");
        let host = Arc::new(HostFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 10,
                roots: vec![root(ProcessOrigin::Host, 1, ProcessKind::Terminal)],
            },
            terminated: Default::default(),
            fail: Default::default(),
        });
        let local = Arc::new(LocalFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 20,
                roots: vec![root(ProcessOrigin::Desktop, 2, ProcessKind::Agent)],
            },
            terminated: Default::default(),
        });
        let mut session = ProcessSession::new(host, Some(local));
        assert!(session.refresh(Some(&workspace)).unwrap());
        let snapshot = session.snapshot();
        assert_eq!(snapshot.sampled_at_ms, 20);
        assert_eq!(snapshot.roots.len(), 2);
        assert_eq!(snapshot.roots[0].origin, ProcessOrigin::Host);
        assert_eq!(snapshot.roots[1].origin, ProcessOrigin::Desktop);
        assert!(!session.refresh(Some(&workspace)).unwrap());
    }

    #[test]
    fn a_host_failure_keeps_the_previous_host_roots_and_reports_staleness() {
        let workspace = WorkspaceId::new("workspace-1");
        let host = Arc::new(HostFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 10,
                roots: vec![root(ProcessOrigin::Host, 1, ProcessKind::Terminal)],
            },
            terminated: Default::default(),
            fail: Default::default(),
        });
        let local = Arc::new(LocalFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 20,
                roots: vec![root(ProcessOrigin::Desktop, 2, ProcessKind::Desktop)],
            },
            terminated: Default::default(),
        });
        let mut session = ProcessSession::new(host.clone(), Some(local));
        session.refresh(Some(&workspace)).unwrap();
        assert!(session.host_error().is_none());

        host.fail.store(true, std::sync::atomic::Ordering::Release);
        session.refresh(Some(&workspace)).unwrap();
        let snapshot = session.snapshot();
        assert_eq!(snapshot.roots.len(), 2);
        assert!(
            snapshot
                .roots
                .iter()
                .any(|root| root.origin == ProcessOrigin::Host && root.pid == 1)
        );
        assert_eq!(session.host_error(), Some("host unavailable"));
    }

    #[test]
    fn a_workspace_switch_drops_stale_host_roots() {
        let first = WorkspaceId::new("workspace-1");
        let second = WorkspaceId::new("workspace-2");
        let host = Arc::new(HostFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 10,
                roots: vec![root(ProcessOrigin::Host, 1, ProcessKind::Terminal)],
            },
            terminated: Default::default(),
            fail: Default::default(),
        });
        let local = Arc::new(LocalFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 20,
                roots: vec![root(ProcessOrigin::Desktop, 2, ProcessKind::Desktop)],
            },
            terminated: Default::default(),
        });
        let mut session = ProcessSession::new(host.clone(), Some(local));
        session.refresh(Some(&first)).unwrap();
        assert!(
            session
                .snapshot()
                .roots
                .iter()
                .any(|root| root.origin == ProcessOrigin::Host)
        );

        host.fail.store(true, std::sync::atomic::Ordering::Release);
        session.refresh(Some(&second)).unwrap();
        assert!(
            session
                .snapshot()
                .roots
                .iter()
                .all(|root| root.origin != ProcessOrigin::Host)
        );
        assert_eq!(session.host_error(), Some("host unavailable"));
    }

    #[test]
    fn desktop_values_survive_a_host_snapshot_failure() {
        struct FailingHost;
        impl ProcessConnection for FailingHost {
            fn snapshot(&self, _: &WorkspaceId) -> Result<ProcessSnapshot, ProcessError> {
                Err(ProcessError::new(ProcessErrorKind::Io, "host unavailable"))
            }
            fn terminate(&self, _: &WorkspaceId, _: &ProcessRootId) -> Result<(), ProcessError> {
                Err(ProcessError::new(ProcessErrorKind::Io, "host unavailable"))
            }
        }
        let workspace = WorkspaceId::new("workspace-1");
        let local = Arc::new(LocalFixture {
            snapshot: ProcessSnapshot {
                sampled_at_ms: 20,
                roots: vec![root(ProcessOrigin::Desktop, 2, ProcessKind::Desktop)],
            },
            terminated: Default::default(),
        });
        let mut session = ProcessSession::new(Arc::new(FailingHost), Some(local));
        assert!(session.refresh(Some(&workspace)).unwrap());
        assert_eq!(session.snapshot().roots.len(), 1);
        assert_eq!(session.snapshot().roots[0].origin, ProcessOrigin::Desktop);
        assert_eq!(session.host_error(), Some("host unavailable"));
    }

    #[test]
    fn termination_is_sent_to_the_origin_that_owns_the_root() {
        let workspace = WorkspaceId::new("workspace-1");
        let host = Arc::new(HostFixture {
            snapshot: ProcessSnapshot::default(),
            terminated: Default::default(),
            fail: Default::default(),
        });
        let local = Arc::new(LocalFixture {
            snapshot: ProcessSnapshot::default(),
            terminated: Default::default(),
        });
        let mut session = ProcessSession::new(host.clone(), Some(local.clone()));
        let host_id = ProcessRootId::try_new("process-host").unwrap();
        let desktop_id = ProcessRootId::try_new("process-desktop").unwrap();
        session
            .terminate(Some(&workspace), ProcessOrigin::Host, &host_id)
            .unwrap();
        session
            .terminate(Some(&workspace), ProcessOrigin::Desktop, &desktop_id)
            .unwrap();
        assert_eq!(*host.terminated.lock().unwrap(), vec![host_id]);
        assert_eq!(*local.terminated.lock().unwrap(), vec![desktop_id]);
    }
}
