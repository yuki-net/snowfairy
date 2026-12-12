use sf_host::BackendHost;
use sf_workspace::client_state::WorkspaceDialog;
use std::{path::PathBuf, sync::Arc};

pub(super) struct NoDialog;

pub(super) fn terminal_test_host() -> (tempfile::TempDir, BackendHost) {
    let state = tempfile::tempdir().unwrap();
    let host = BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
    (state, host)
}

pub(super) fn terminal_test_backend(
    host: &BackendHost,
) -> Arc<dyn sf_protocol::terminal::TerminalBackend> {
    let client: sf_host::BackendClient = host.clone().into();
    client.terminals()
}

impl WorkspaceDialog for NoDialog {
    fn choose_workspace_path(&self) -> Option<PathBuf> {
        None
    }
    fn choose_save_path(&self, _: &str) -> Option<PathBuf> {
        None
    }
}
