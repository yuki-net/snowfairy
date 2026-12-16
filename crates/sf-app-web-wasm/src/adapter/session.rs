//! ページから使う接続とWorkbench操作。通信形式はDesktopと同じ共通Clientを使う。

use std::rc::Rc;

use futures_channel::mpsc;
use futures_util::StreamExt;
use sf_app_core::workbench::{get, update};
use sf_client::AsyncHostConnection;
use sf_protocol::wire::{
    ClientKind, EventBody, EventEnvelope, RequestBody, WorkspaceConnectRequest, WorkspaceId,
};
use sf_protocol::workbench::{ConversationViewState, WorkbenchReplica, WorkbenchWritePlan};
use wasm_bindgen::prelude::*;

use crate::adapter::connection::BrowserConnection;

/// invite v2 の fragment から WebSocket の接続先を作る。
///
/// 検証用 API は page URL を渡す場合と、現在のページの fragment を使う場合の
/// どちらでも動くようにする。
fn endpoint_from_fragment(
    url: &str,
) -> Result<sf_app_core::browser_endpoint::WebEndpoint, JsValue> {
    let hash = url
        .split_once('#')
        .map(|(_, hash)| format!("#{hash}"))
        .or_else(|| {
            web_sys::window()
                .and_then(|window| window.location().hash().ok())
                .filter(|hash| !hash.is_empty())
        })
        .ok_or_else(|| JsValue::from_str("招待 fragment がありません"))?;
    let invite = sf_protocol::wire::InviteFragment::parse(&hash)
        .map_err(|error| JsValue::from_str(&error))?;
    sf_app_core::browser_endpoint::WebEndpoint::from_host(invite.host())
        .map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub struct WebSession {
    connection: Rc<BrowserConnection>,
    workspace: WorkspaceId,
    replica: WorkbenchReplica,
    events: Option<mpsc::Receiver<EventEnvelope>>,
    credential: Option<String>,
}

#[wasm_bindgen]
impl WebSession {
    /// pairing tokenまたは保存済みcredentialで接続し、Workbenchの正本を取得する。
    #[wasm_bindgen(js_name = connect)]
    pub async fn connect(
        url: String,
        client_id: String,
        workspace: String,
        token: Option<String>,
        credential: Option<String>,
    ) -> Result<WebSession, JsValue> {
        let workspace = WorkspaceId::try_new(workspace)
            .map_err(|_| JsValue::from_str("Workspace IDが不正です"))?;
        let endpoint = endpoint_from_fragment(&url)?;
        let connected =
            sf_client::browser::connect_web_client(sf_client::browser::WebClientConnectOptions {
                endpoint: &endpoint,
                workspace: Some(workspace.clone()),
                client_id: &client_id,
                client_name: "snowfairy-web-test",
                client_kind: ClientKind::Web,
                token: token.as_deref(),
                credential: credential.as_deref(),
                capabilities: sf_app_core::web_capabilities::CAPABILITIES,
            })
            .await
            .map_err(|error| JsValue::from_str(&error))?;
        let credential = connected.credential;
        let mut connection = Rc::new(connected.connection);
        let events = Rc::get_mut(&mut connection)
            .ok_or_else(|| JsValue::from_str("接続を初期化できません"))?
            .take_events()
            .ok_or_else(|| JsValue::from_str("イベント購読を開始できません"))?;
        match AsyncHostConnection::request(
            &*connection,
            RequestBody::WorkspaceConnect(WorkspaceConnectRequest {
                workspace_id: workspace.clone(),
            }),
        )
        .await
        {
            Ok(_) => {}
            Err(error) => return Err(JsValue::from_str(&error)),
        }
        let snapshot = get(&*connection, &workspace)
            .await
            .map_err(|error| JsValue::from_str(&error))?;
        let mut replica = WorkbenchReplica::default();
        replica
            .open(snapshot)
            .map_err(|error| JsValue::from_str(&error))?;
        Ok(Self {
            connection,
            workspace,
            replica,
            events: Some(events),
            credential,
        })
    }

    /// pairing直後だけ返る。ページはlocalStorageへ保存し、次回以降の認証に使う。
    #[wasm_bindgen(js_name = takeCredential)]
    pub fn take_credential(&mut self) -> Option<String> {
        self.credential.take()
    }

    #[wasm_bindgen(js_name = stateJson)]
    pub fn state_json(&self) -> Result<String, JsValue> {
        let confirmed = self.replica.confirmed().cloned().unwrap_or_default();
        serde_json::to_string(&serde_json::json!({
            "revision": confirmed.revision,
            "view": confirmed.view,
            "pending": self.replica.pending().is_some(),
            "conflict": self.replica.conflict(),
        }))
        .map_err(|_| JsValue::from_str("状態をJSONにできません"))
    }

    /// 変更をHostへ送る。明示的操作として競合時は最新revisionで自動再送し、
    /// 上限超過時はリモート採用で収束させる。競合を `Err` で返さない。
    #[wasm_bindgen(js_name = saveJson)]
    pub async fn save_json(&mut self, view_json: String) -> Result<String, JsValue> {
        let view: ConversationViewState = serde_json::from_str(&view_json)
            .map_err(|_| JsValue::from_str("Workbenchの形式が不正です"))?;
        let mut plan = self
            .replica
            .stage(view)
            .map_err(|error| JsValue::from_str(&error))?;
        if let WorkbenchWritePlan::Conflict(_) = plan {
            match self
                .replica
                .resolve_explicit_conflict()
                .map_err(|error| JsValue::from_str(&error))?
            {
                sf_protocol::workbench::ExplicitResolution::Resend(next) => plan = next,
                sf_protocol::workbench::ExplicitResolution::Adopted(_) => {
                    return self.state_json();
                }
            }
        }
        let WorkbenchWritePlan::Update { revision, view } = plan else {
            return self.state_json();
        };
        let mut result = update(&*self.connection, &self.workspace, revision, &view)
            .await
            .map_err(|error| JsValue::from_str(&error))?;
        loop {
            match self
                .replica
                .finish(result)
                .map_err(|error| JsValue::from_str(&error))?
            {
                sf_protocol::workbench::WorkbenchUpdate::Updated(_) => break,
                sf_protocol::workbench::WorkbenchUpdate::Conflict(_) => match self
                    .replica
                    .resolve_explicit_conflict()
                    .map_err(|error| JsValue::from_str(&error))?
                {
                    sf_protocol::workbench::ExplicitResolution::Resend(next) => {
                        let WorkbenchWritePlan::Update { revision, view } = next else {
                            return self.state_json();
                        };
                        result = update(&*self.connection, &self.workspace, revision, &view)
                            .await
                            .map_err(|error| JsValue::from_str(&error))?;
                    }
                    sf_protocol::workbench::ExplicitResolution::Adopted(_) => break,
                },
            }
        }
        self.state_json()
    }

    #[wasm_bindgen(js_name = acceptRemoteJson)]
    pub fn accept_remote_json(&mut self) -> Result<String, JsValue> {
        self.replica
            .accept_remote()
            .map_err(|error| JsValue::from_str(&error))?;
        self.state_json()
    }

    #[wasm_bindgen(js_name = retryLocalJson)]
    pub async fn retry_local_json(&mut self) -> Result<String, JsValue> {
        // 自動収束後は競合が残らないため、手動再送は互換のための no-op とする。
        if self.replica.conflict().is_none() {
            return self.state_json();
        }
        let pending = self
            .replica
            .prepare_retry()
            .map_err(|error| JsValue::from_str(&error))?;
        let plan = self
            .replica
            .stage(pending)
            .map_err(|error| JsValue::from_str(&error))?;
        if let WorkbenchWritePlan::Update { revision, view } = plan {
            let result = update(&*self.connection, &self.workspace, revision, &view)
                .await
                .map_err(|error| JsValue::from_str(&error))?;
            self.replica
                .finish(result)
                .map_err(|error| JsValue::from_str(&error))?;
        }
        self.state_json()
    }

    /// v2 パネルの wire 要求を送り、応答を JSON で返す。他の要求は受け付けない。
    #[wasm_bindgen(js_name = panelsRequestJson)]
    pub async fn panels_request_json(&self, body_json: String) -> Result<String, JsValue> {
        let body: RequestBody = serde_json::from_str(&body_json)
            .map_err(|_| JsValue::from_str("要求の形式が不正です"))?;
        if !matches!(
            body,
            RequestBody::HostV2PanelsList(_) | RequestBody::HostV2PanelsAction(_)
        ) {
            return Err(JsValue::from_str("パネル以外の要求は送れません"));
        }
        let response = AsyncHostConnection::request(&*self.connection, body)
            .await
            .map_err(|error| JsValue::from_str(&error))?;
        serde_json::to_string(&response).map_err(|_| JsValue::from_str("応答をJSONにできません"))
    }

    /// 他のClientの変更通知を購読する。通知後はページがrefreshJsonで正本を取り直す。
    #[wasm_bindgen(js_name = startEvents)]
    pub fn start_events(&mut self, callback: js_sys::Function) -> Result<(), JsValue> {
        let mut events = self
            .events
            .take()
            .ok_or_else(|| JsValue::from_str("イベント購読がありません"))?;
        wasm_bindgen_futures::spawn_local(async move {
            while let Some(event) = events.next().await {
                if matches!(event.body, EventBody::WorkbenchChanged { .. })
                    && callback.call0(&JsValue::NULL).is_err()
                {
                    return;
                }
            }
            let _ = callback.call0(&JsValue::NULL);
        });
        Ok(())
    }

    /// Hostから正本を取り直す。未確定値と競合は失わない。
    #[wasm_bindgen(js_name = refreshJson)]
    pub async fn refresh_json(&mut self) -> Result<String, JsValue> {
        let snapshot = get(&*self.connection, &self.workspace)
            .await
            .map_err(|error| JsValue::from_str(&error))?;
        self.replica
            .refresh(snapshot)
            .map_err(|error| JsValue::from_str(&error))?;
        self.state_json()
    }
}
