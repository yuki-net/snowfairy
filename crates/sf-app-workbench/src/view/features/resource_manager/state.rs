use std::time::Duration;

use gpui::Context;
use sf_files::state::ProcessSession;
use sf_protocol::ids::WorkspaceId;
use sf_protocol::process::{ProcessOrigin, ProcessRootId, ProcessSnapshot};

use sf_app_shell::runtime::client_adapter::ClientWorker;

use super::{ProcessPanelState, ResourceManagerFeature};

/// Resource Manager 専用 worker。Document の編集・保存と同じ worker を占有しない。
pub struct ProcessWorker {
    session: ProcessSession,
    workspace: Option<WorkspaceId>,
}

impl ProcessWorker {
    pub fn new(session: ProcessSession, workspace: Option<WorkspaceId>) -> Self {
        Self { session, workspace }
    }

    fn set_workspace(&mut self, workspace: Option<WorkspaceId>) {
        self.workspace = workspace;
    }

    fn refresh(&mut self) -> Result<(ProcessSnapshot, Option<String>), String> {
        self.session
            .refresh(self.workspace.as_ref())
            .map_err(|error| error.to_string())?;
        Ok((
            self.session.snapshot().clone(),
            self.session.host_error().map(ToOwned::to_owned),
        ))
    }

    fn terminate(&mut self, origin: ProcessOrigin, root_id: &ProcessRootId) -> Result<(), String> {
        self.session
            .terminate(self.workspace.as_ref(), origin, root_id)
            .map_err(|error| error.to_string())
    }
}

include!("refresh_schedule.rs");
