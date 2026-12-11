use super::*;

impl LocalTerminalBackend {
    /// Host 設定で許可された profile だけを起動できる backend を作る。
    pub fn with_profiles(profiles: TerminalProfiles) -> Self {
        Self {
            terminals: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(AtomicU64::new(0)),
            profiles: Arc::new(profiles),
            changes: ChangeNotifier::new(),
        }
    }

    pub(super) fn lock(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, HashMap<String, LiveTerminal>>, TerminalError> {
        self.terminals
            .lock()
            .map_err(|_| TerminalError::new("Terminal state lock failed"))
    }
}

pub(super) fn read_terminal_stream<R: Read>(
    mut reader: R,
    sender: mpsc::Sender<RawTerminalEvent>,
    notify: impl Fn(),
) {
    let mut buffer = [0; 4096];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(length) => {
                if sender
                    .send(RawTerminalEvent::Output(buffer[..length].to_vec()))
                    .is_err()
                {
                    break;
                }
                notify();
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::UnexpectedEof
                ) =>
            {
                break;
            }
            Err(error) => {
                let _ = sender.send(RawTerminalEvent::Failed(error.to_string()));
                break;
            }
        }
    }
}
