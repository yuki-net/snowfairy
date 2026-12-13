//! ブラウザーから Host の v2 宣言パネルを取得し、操作を送る。

use std::rc::Rc;

use sf_client::browser::BrowserConnection;
use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::extension_ui::{
    HostPanel, PanelsActionOutcome, PanelsConnection, PanelsError, PanelsErrorKind, PanelsFuture,
    UiActionEvent,
};
use sf_protocol::wire::{
    HostV2PanelsActionRequest, HostV2PanelsListRequest, RequestBody, ResponseBody,
};

use super::session::BACKEND;
use super::transport::request_dispatch;

/// 現在の接続を使う `PanelsConnection`。状態は thread_local にあるため空でよい。
#[derive(Clone, Copy)]
pub struct WebPanels;

fn connection() -> Result<Rc<BrowserConnection>, PanelsError> {
    BACKEND.with(|backend| {
        backend
            .borrow()
            .as_ref()
            .map(|state| state.connection.clone())
            .ok_or_else(|| unavailable("Host に接続していません"))
    })
}

fn unavailable(message: impl Into<String>) -> PanelsError {
    PanelsError::new(PanelsErrorKind::Unavailable, message)
}

impl PanelsConnection for WebPanels {
    // 対象 Workspace は接続の認可が決めるため、引数の指定は使わない。
    fn list(&self, _workspace: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>> {
        Box::pin(async {
            let connection = connection()?;
            let body = RequestBody::HostV2PanelsList(HostV2PanelsListRequest {});
            match request_dispatch(&connection, body)
                .await
                .map_err(unavailable)?
            {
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
                _ => Err(unavailable("Unexpected panels response")),
            }
        })
    }

    fn action(
        &self,
        _workspace: Option<&WorkspaceId>,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> PanelsFuture<PanelsActionOutcome> {
        let request = HostV2PanelsActionRequest {
            extension_id: extension_id.to_owned(),
            action: event.action.as_str().to_owned(),
            node: event.node.as_str().to_owned(),
            item: event.item.as_ref().map(|item| item.as_str().to_owned()),
            value: event.value.clone(),
            confirmed,
        };
        Box::pin(async move {
            let connection = connection()?;
            match request_dispatch(&connection, RequestBody::HostV2PanelsAction(request))
                .await
                .map_err(|error| PanelsError::new(PanelsErrorKind::NotOwned, error))?
            {
                ResponseBody::HostV2PanelsAction(response) if response.needs_confirmation => {
                    Ok(PanelsActionOutcome::NeedsConfirmation)
                }
                ResponseBody::HostV2PanelsAction(response) => Ok(PanelsActionOutcome::Called(
                    response.result.unwrap_or_default(),
                )),
                _ => Err(unavailable("Unexpected panels response")),
            }
        })
    }
}
