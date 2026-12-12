use super::*;

impl ExtensionSupervisor {
    /// UI スレッドを待たせないよう、起動・再起動と IPC は監督スレッドで行う。
    pub fn start(executable: PathBuf, components: Vec<ComponentImage>) -> Self {
        Self::start_with_handler(executable, components, None)
    }

    pub fn start_with_handler(
        executable: PathBuf,
        components: Vec<ComponentImage>,
        handler: Option<Arc<dyn HostCallHandler>>,
    ) -> Self {
        Self::start_images(
            executable,
            components
                .into_iter()
                .map(|image| RuntimeImage {
                    image,
                    native: false,
                })
                .collect(),
            handler,
        )
    }

    /// 署名・互換性検証済み native image を別プロセスに渡す。
    ///
    /// # Safety
    /// 全 native image が信頼できる実行コードであることを呼び出し側が保証する。
    #[cfg(windows)]
    pub unsafe fn start_with_verified_native(
        executable: PathBuf,
        components: Vec<ComponentImage>,
        native: Vec<ComponentImage>,
        handler: Option<Arc<dyn HostCallHandler>>,
    ) -> Self {
        let images = components
            .into_iter()
            .map(|image| RuntimeImage {
                image,
                native: false,
            })
            .chain(native.into_iter().map(|mut image| {
                image.require_dispatch = true;
                RuntimeImage {
                    image,
                    native: true,
                }
            }))
            .collect();
        Self::start_images(executable, images, handler)
    }

    fn start_images(
        executable: PathBuf,
        components: Vec<RuntimeImage>,
        handler: Option<Arc<dyn HostCallHandler>>,
    ) -> Self {
        let (stop, receiver) = mpsc::channel();
        let (calls, call_receiver) = mpsc::sync_channel(16);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let status = Arc::new(Mutex::new(SupervisorStatus::Starting));
        let disconnects = Arc::new(Mutex::new(Disconnects::default()));
        let pending_disconnects = Arc::clone(&disconnects);
        let watch_events = watch_event_queue();
        let pending_watch_events = Arc::clone(&watch_events);
        let state = Arc::clone(&status);
        let thread = thread::spawn(move || {
            supervise(
                &executable,
                &components,
                receiver,
                call_receiver,
                (
                    &worker_cancelled,
                    &pending_disconnects,
                    &pending_watch_events,
                ),
                &state,
                handler.as_deref(),
            )
        });
        Self {
            stop,
            calls,
            cancelled,
            thread: Some(thread),
            status,
            disconnects,
            watch_events,
        }
    }

    /// 監視通知の送信 queue。呼び出し側がここへ積み、監督スレッドが拡張へ送る。
    pub fn watch_events(&self) -> WatchEventQueue {
        Arc::clone(&self.watch_events)
    }

    /// 切断通知は I/O を行わず監督スレッドへ渡す。過負荷時は所有権のみ解放する。
    pub fn session_disconnected(&self, context: InvocationContext) {
        if !context.valid() {
            return;
        }
        if let Ok(mut events) = self.disconnects.lock() {
            events.push(context);
        }
    }

    /// 接続に属さない Host 内部処理専用。外部の要求は dispatch_with_context を使う。
    /// 同期呼び出しのため UI スレッドから直接実行しない。
    pub fn dispatch_host_internal(
        &self,
        id: &str,
        operation: &str,
        payload: &str,
    ) -> Result<String, String> {
        self.dispatch_with_context(
            id,
            operation,
            payload,
            &InvocationContext {
                session: "host-internal".into(),
                workspace: "host".into(),
            },
        )
    }

    pub fn dispatch_with_context(
        &self,
        id: &str,
        operation: &str,
        payload: &str,
        context: &InvocationContext,
    ) -> Result<String, String> {
        if !context.valid()
            || id.len() > 128
            || operation.is_empty()
            || operation.len() > 256
            || payload.len() > MAX_DISPATCH_BYTES
        {
            return Err("invalid dispatch request".into());
        }
        let (reply, receiver) = mpsc::channel();
        let abandoned = Arc::new(AtomicBool::new(false));
        self.calls
            .try_send(Dispatch {
                id: id.into(),
                operation: operation.into(),
                payload: payload.into(),
                context: context.clone(),
                abandoned: Arc::clone(&abandoned),
                reply,
            })
            .map_err(|_| "extension dispatch queue unavailable".to_owned())?;
        match receiver.recv_timeout(REQUEST_TIMEOUT + Duration::from_secs(1)) {
            Ok(result) => result,
            Err(_) => {
                abandoned.store(true, Ordering::Release);
                Err("extension dispatch timed out; operation may have executed".into())
            }
        }
    }

    pub fn status(&self) -> SupervisorStatus {
        self.status.lock().map_or_else(
            |_| SupervisorStatus::Stopped {
                reason: "拡張ホストの状態を取得できません".to_owned(),
            },
            |status| status.clone(),
        )
    }
}
