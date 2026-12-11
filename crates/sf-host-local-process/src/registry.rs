use super::*;

impl LocalProcessRegistry {
    pub fn new(origin: ProcessOrigin) -> Arc<Self> {
        Self::with_settings(origin, SAMPLE_INTERVAL, SAMPLE_RETENTION, EXITED_RETENTION)
    }

    /// テストや短寿命の Host で計測間隔を変える。
    pub fn with_interval(origin: ProcessOrigin, interval: Duration) -> Arc<Self> {
        Self::with_settings(origin, interval, SAMPLE_RETENTION, EXITED_RETENTION)
    }

    pub fn with_settings(
        origin: ProcessOrigin,
        interval: Duration,
        sample_limit: usize,
        exited_retention: Duration,
    ) -> Arc<Self> {
        let interval = interval.max(Duration::from_millis(10));
        let state = Arc::new(Mutex::new(RegistryState {
            origin,
            roots: BTreeMap::new(),
            next_root: AtomicU64::new(1),
            sample_limit: sample_limit.max(1),
            exited_retention,
        }));
        let registry = Arc::new(Self {
            inner: state,
            stop: Mutex::new(None),
            worker: Mutex::new(None),
        });
        registry
            .register(ProcessRootSpec {
                workspace: None,
                kind: match origin {
                    ProcessOrigin::Host => sf_protocol::process::ProcessKind::Host,
                    ProcessOrigin::Desktop => sf_protocol::process::ProcessKind::Desktop,
                },
                owner: ProcessOwner::new(
                    match origin {
                        ProcessOrigin::Host => sf_protocol::process::ProcessKind::Host,
                        ProcessOrigin::Desktop => sf_protocol::process::ProcessKind::Desktop,
                    },
                    None,
                ),
                pid: std::process::id(),
                label: match origin {
                    ProcessOrigin::Host => "Host".to_owned(),
                    ProcessOrigin::Desktop => "Desktop".to_owned(),
                },
            })
            // 自身のトークンを取得できない環境でも Host / Desktop の起動を止めない。
            // 自身の root は終了対象にしないため、未登録でも安全側に倒れる。
            .ok();

        let (stop, receiver) = mpsc::channel();
        let sampler_state = registry.inner.clone();
        let worker = thread::Builder::new()
            .name("snowfairy-process-sampler".to_owned())
            .spawn(move || {
                let mut system = System::new();
                while let Err(mpsc::RecvTimeoutError::Timeout) = receiver.recv_timeout(interval) {
                    sample(&sampler_state, &mut system);
                }
            })
            .ok();
        if let Ok(mut slot) = registry.stop.lock() {
            *slot = Some(stop);
        }
        if let Ok(mut slot) = registry.worker.lock() {
            *slot = worker;
        }
        registry
    }
}

impl Drop for LocalProcessRegistry {
    fn drop(&mut self) {
        if let Ok(stop) = self.stop.get_mut()
            && let Some(stop) = stop.take()
        {
            let _ = stop.send(());
        }
        if let Ok(worker) = self.worker.get_mut()
            && let Some(worker) = worker.take()
        {
            let _ = worker.join();
        }
    }
}

impl ProcessRegistry for LocalProcessRegistry {
    fn origin(&self) -> ProcessOrigin {
        self.inner
            .lock()
            .map(|state| state.origin)
            .unwrap_or(ProcessOrigin::Host)
    }

    fn register(&self, spec: ProcessRootSpec) -> Result<ProcessRootId, ProcessError> {
        if spec.pid == 0 {
            return Err(ProcessError::new(
                ProcessErrorKind::Io,
                "process pid must be greater than zero",
            ));
        }
        // 最初のサンプル前でも PID 再利用を判定できるよう、登録時に OS のトークンと
        // 開始識別子を確定する。トークンを取得できない root（登録前に消えた PID など）は
        // 所有対象にしない（別プロセスを誤って管理・終了しないため fail-closed）。
        let (token, identity, started_at_secs) =
            acquire_process_token(spec.pid).ok_or_else(|| {
                ProcessError::new(
                    ProcessErrorKind::Io,
                    "process identity could not be verified",
                )
            })?;
        // 表示用の開始時刻。取得できない場合は登録時刻で代用する。
        let started_at_ms = if started_at_secs > 0 {
            started_at_secs.saturating_mul(1_000)
        } else {
            now_ms()
        };
        let mut state = self
            .inner
            .lock()
            .map_err(|_| ProcessError::new(ProcessErrorKind::Io, "process registry unavailable"))?;
        let sequence = state.next_root.fetch_add(1, Ordering::Relaxed);
        let root_id = ProcessRootId::try_new(format!(
            "process-{}-{}-{sequence}",
            std::process::id(),
            spec.pid
        ))
        .map_err(|_| ProcessError::new(ProcessErrorKind::Io, "process root id overflow"))?;
        state.roots.insert(
            root_id.clone(),
            RootState {
                spec,
                started_at_ms,
                identity,
                token,
                state: ProcessState::Running,
                exited_at: None,
                cpu_centipercent: 0,
                memory_bytes: 0,
                samples: VecDeque::new(),
                nodes: Vec::new(),
            },
        );
        Ok(root_id)
    }

    fn unregister(&self, root_id: &ProcessRootId) {
        if let Ok(mut state) = self.inner.lock() {
            state.roots.remove(root_id);
        }
    }

    fn snapshot(&self, workspace: Option<&WorkspaceId>) -> ProcessSnapshot {
        let Ok(state) = self.inner.lock() else {
            return ProcessSnapshot::default();
        };
        let roots = state
            .roots
            .iter()
            .filter(|(_, root)| {
                root.spec.workspace.is_none()
                    || workspace
                        .is_some_and(|workspace| root.spec.workspace.as_ref() == Some(workspace))
            })
            .map(|(root_id, root)| root.public(state.origin, root_id))
            .collect();
        ProcessSnapshot {
            sampled_at_ms: now_ms(),
            roots,
        }
    }

    fn terminate(
        &self,
        workspace: Option<&WorkspaceId>,
        root_id: &ProcessRootId,
    ) -> Result<(), ProcessError> {
        let (pid, identity, token) = {
            let state = self.inner.lock().map_err(|_| {
                ProcessError::new(ProcessErrorKind::Io, "process registry unavailable")
            })?;
            let root = state.roots.get(root_id).ok_or_else(|| {
                ProcessError::new(ProcessErrorKind::NotFound, "process root was not found")
            })?;
            if root.spec.kind.is_self() {
                return Err(ProcessError::new(
                    ProcessErrorKind::NotOwned,
                    "Host and Desktop processes cannot be terminated here",
                ));
            }
            if root.spec.workspace.as_ref() != workspace {
                return Err(ProcessError::new(
                    ProcessErrorKind::NotOwned,
                    "process root belongs to another workspace",
                ));
            }
            if root.state == ProcessState::Exited {
                return Ok(());
            }
            (root.spec.pid, root.identity, Arc::clone(&root.token))
        };
        // 終了は登録時のトークンに対してだけ行う。PID の再解決はしない。
        token.terminate_tree(pid, identity)?;
        if let Ok(mut state) = self.inner.lock()
            && let Some(root) = state.roots.get_mut(root_id)
        {
            root.state = ProcessState::Exited;
            root.cpu_centipercent = 0;
            root.memory_bytes = 0;
            root.exited_at.get_or_insert_with(Instant::now);
        }
        Ok(())
    }
}
