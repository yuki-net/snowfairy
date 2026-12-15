use crate::BackendClient;
use crate::adapter::client::Client;
use sf_protocol::extension_ui::{
    HostPanel, PanelsActionOutcome, PanelsConnection, PanelsError, PanelsErrorKind, PanelsFuture,
    UiActionEvent,
};
use sf_protocol::ids::WorkspaceId;
use sf_protocol::process::{
    ProcessConnection, ProcessError, ProcessErrorKind, ProcessRootId, ProcessSnapshot,
};
use sf_protocol::wire::{
    HostV2PanelsActionRequest, HostV2PanelsListRequest, RequestBody, ResponseBody, SessionId,
    WorkspaceOperation as Operation, WorkspaceOperationRequest,
    WorkspaceOperationResponse as Outcome,
};

pub(super) struct Connections {
    host: BackendClient,
    clients: std::sync::Mutex<std::collections::HashMap<sf_protocol::wire::WorkspaceId, Client>>,
}
impl Connections {
    pub(super) fn new(host: BackendClient) -> Self {
        Self {
            host,
            clients: Default::default(),
        }
    }
    pub(super) fn connect(
        &self,
        workspace: sf_protocol::wire::WorkspaceId,
    ) -> Result<Client, String> {
        let mut clients = self
            .clients
            .lock()
            .map_err(|_| "Workspace接続を取得できません")?;
        if let Some(client) = clients.get(&workspace) {
            return Ok(client.clone());
        }
        let client = self
            .host
            .connect_workspace(workspace.clone())
            .map_err(|error| error.to_string())?;
        clients.insert(workspace, client.clone());
        Ok(client)
    }

    /// 接続済み Client の Session。リモート接続ではこの Session が操作権の caller になる。
    pub(super) fn session_id(&self) -> Option<SessionId> {
        self.clients.lock().ok()?.values().next()?.session_id()
    }
}

fn client(host: &Connections, workspace: &WorkspaceId) -> Result<Client, String> {
    let workspace =
        sf_protocol::wire::WorkspaceId::try_from(workspace).map_err(|error| error.to_string())?;
    host.connect(workspace)
}
fn execute(
    host: &Connections,
    workspace: &WorkspaceId,
    operation: Operation,
) -> Result<Outcome, String> {
    let client = client(host, workspace)?;
    match client
        .request(RequestBody::WorkspaceExecute(WorkspaceOperationRequest {
            workspace_id: client.workspace_id().clone(),
            operation,
        }))
        .map_err(|error| error.to_string())?
    {
        ResponseBody::WorkspaceExecute(result) => Ok(result),
        ResponseBody::Error(error) => Err(error
            .detail
            .unwrap_or_else(|| error.code.as_str().to_owned())),
        _ => Err("Unexpected workspace response".to_owned()),
    }
}

pub(super) struct HostProcesses {
    host: Connections,
}

impl HostProcesses {
    pub fn new(host: BackendClient) -> Self {
        Self {
            host: Connections::new(host),
        }
    }
}

fn process_error(error: impl std::fmt::Display) -> ProcessError {
    ProcessError::new(ProcessErrorKind::Io, error.to_string())
}

impl ProcessConnection for HostProcesses {
    fn snapshot(&self, workspace: &WorkspaceId) -> Result<ProcessSnapshot, ProcessError> {
        match execute(&self.host, workspace, Operation::Processes).map_err(process_error)? {
            Outcome::Processes(snapshot) => Ok(snapshot),
            _ => Err(process_error("Unexpected process snapshot")),
        }
    }

    fn terminate(
        &self,
        workspace: &WorkspaceId,
        root_id: &ProcessRootId,
    ) -> Result<(), ProcessError> {
        match execute(
            &self.host,
            workspace,
            Operation::TerminateProcess {
                root_id: root_id.clone(),
            },
        )
        .map_err(process_error)?
        {
            Outcome::Completed => Ok(()),
            _ => Err(process_error("Unexpected process termination")),
        }
    }
}

fn panels_error(error: impl std::fmt::Display) -> PanelsError {
    PanelsError::new(PanelsErrorKind::Unavailable, error.to_string())
}

pub(super) struct HostPanels {
    host: std::sync::Arc<Connections>,
}

impl HostPanels {
    pub fn new(host: BackendClient) -> Self {
        Self {
            host: std::sync::Arc::new(Connections::new(host)),
        }
    }
}

/// 要求は接続の Workspace を持つ。Host はそれを `workspaceRoot` として拡張へ渡すため、
/// 表示中の Workspace で接続を選ぶ。指定が無ければ最初の Workspace で束ねる。
fn panels_request(
    host: &Connections,
    workspace: Option<&WorkspaceId>,
    body: RequestBody,
) -> Result<ResponseBody, PanelsError> {
    let client = match workspace {
        Some(workspace) => client(host, workspace).map_err(panels_error)?,
        None => {
            let workspace = host
                .host
                .roots()
                .map_err(panels_error)?
                .into_iter()
                .next()
                .map(|(_, workspace)| workspace)
                .ok_or_else(|| panels_error("no workspace is available"))?;
            host.connect(workspace).map_err(panels_error)?
        }
    };
    client.request(body).map_err(panels_error)
}

fn detail(error: sf_protocol::wire::ProtocolError) -> String {
    error
        .detail
        .unwrap_or_else(|| error.code.as_str().to_owned())
}

impl PanelsConnection for HostPanels {
    fn list(&self, workspace: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>> {
        let host = self.host.clone();
        let workspace = workspace.cloned();
        Box::pin(async move { list_panels(&host, workspace.as_ref()) })
    }

    fn action(
        &self,
        workspace: Option<&WorkspaceId>,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> PanelsFuture<PanelsActionOutcome> {
        let host = self.host.clone();
        let workspace = workspace.cloned();
        let request = HostV2PanelsActionRequest {
            extension_id: extension_id.to_owned(),
            action: event.action.as_str().to_owned(),
            node: event.node.as_str().to_owned(),
            item: event.item.as_ref().map(|item| item.as_str().to_owned()),
            value: event.value.clone(),
            confirmed,
        };
        Box::pin(async move { act_on_panel(&host, workspace.as_ref(), request) })
    }
}

fn list_panels(
    host: &Connections,
    workspace: Option<&WorkspaceId>,
) -> Result<Vec<HostPanel>, PanelsError> {
    let body = RequestBody::HostV2PanelsList(HostV2PanelsListRequest {});
    match panels_request(host, workspace, body)? {
        ResponseBody::HostV2PanelsList(response) => Ok(response
            .panels
            .into_iter()
            .map(|panel| HostPanel {
                extension_id: panel.extension_id,
                panel: panel.panel,
                state: panel.state,
                title: panel.title,
                header: panel.header,
                refresh_after_ms: panel.refresh_after_ms,
            })
            .collect()),
        ResponseBody::Error(error) => Err(panels_error(detail(error))),
        _ => Err(panels_error("Unexpected panels response")),
    }
}

fn act_on_panel(
    host: &Connections,
    workspace: Option<&WorkspaceId>,
    request: HostV2PanelsActionRequest,
) -> Result<PanelsActionOutcome, PanelsError> {
    let body = RequestBody::HostV2PanelsAction(request);
    match panels_request(host, workspace, body)? {
        ResponseBody::HostV2PanelsAction(response) if response.needs_confirmation => {
            Ok(PanelsActionOutcome::NeedsConfirmation)
        }
        ResponseBody::HostV2PanelsAction(response) => Ok(PanelsActionOutcome::Called(
            response.result.unwrap_or_default(),
        )),
        ResponseBody::Error(error) => {
            Err(PanelsError::new(PanelsErrorKind::NotOwned, detail(error)))
        }
        _ => Err(panels_error("Unexpected panels response")),
    }
}
