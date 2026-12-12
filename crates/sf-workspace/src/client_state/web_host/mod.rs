//! Hostへ接続し、GPUI UIの同期Clientへローカル複製を提供する。
//!
//! 読み取りは複製から即座に返し、書き込みは複製へ反映してHostへ非同期送信する。
//! Hostが拒否した場合は正本を取得し直し、次のsnapshotでUIへ反映する。

mod backend;
mod cache;
mod config;
mod conversation;
mod documents;
mod extension_events;
mod extensions;
mod repository;
mod session;
mod switch;
mod transport;

pub use backend::WebBackend;
pub use config::{ConnectionInfo, HostConfig, WorkspaceChoice, connect};
pub use conversation::{restore_snapshot, restore_view};
pub use extension_events::extension_events;
pub use extensions::{
    bind_extension_contributions, can_manage_extensions, dispatch_extension,
    extension_capabilities, extension_contributions, set_extension_capability,
    set_extension_enabled,
};
pub use session::{
    api_workspace, begin_local_session_view, bind_workbench_watch, close_session_view,
    connection_generation, connection_info, document_changes, initial_path, publish_session_view,
    resync_session_view, session_view_changes, session_view_watch, workbench_changes,
};
pub use switch::{finish_workspace_switch, rollback_workspace_switch, switch_workspace};

pub use crate::client_state::web_replica::ROOT;
pub use crate::client_state::web_switch::{terminal_relative_cwd, validate_terminal_sessions};
pub use sf_client::browser_endpoint::WebEndpoint;

/// 子モジュールが `super::` 経由で共有する接続状態。
use extensions::disconnect_extensions;
use session::{BACKEND, DRAINING, SESSION_VIEW, SWITCHING, bound_workbench_watch};
use transport::request;

/// Web の Terminal 出力を Terminal 機能へ渡す継ぎ目。
///
/// 出力の購読は `sf-app-web-wasm` が持ち、本体は購読の配送だけを行う。
pub type TerminalOutputSink =
    fn(&sf_protocol::wire::TerminalId, sf_protocol::terminal::TerminalEvent);

thread_local! {
    static TERMINAL_OUTPUT_SINK: std::cell::Cell<Option<TerminalOutputSink>> =
        const { std::cell::Cell::new(None) };
}

/// entry が Terminal 機能の出力先を登録する。
pub fn set_terminal_output_sink(sink: TerminalOutputSink) {
    TERMINAL_OUTPUT_SINK.with(|slot| slot.set(Some(sink)));
}

/// 接続に届いた Terminal の状態変化を、登録された出力先へ渡す。
pub(crate) fn publish_terminal_output(
    terminal_id: &sf_protocol::wire::TerminalId,
    event: sf_protocol::terminal::TerminalEvent,
) {
    TERMINAL_OUTPUT_SINK.with(|slot| {
        if let Some(sink) = slot.get() {
            sink(terminal_id, event);
        }
    });
}

/// 認証済み接続と現在の Workspace。切替中は使わない。
pub fn terminal_connection() -> Result<
    (
        std::rc::Rc<sf_client::browser::BrowserConnection>,
        sf_protocol::editor_core::WorkspaceId,
    ),
    String,
> {
    if SWITCHING.with(|switching| switching.get()) {
        return Err("Workspace切替中です".into());
    }
    BACKEND
        .with(|backend| {
            let backend = backend.borrow();
            let state = backend.as_ref().ok_or("Host に接続していません")?;
            if !state.extensions_connected {
                return Err("Host に接続していません");
            }
            Ok((state.connection.clone(), state.workspace.clone()))
        })
        .map_err(str::to_owned)
}

/// Terminal 専用 wire の要求を送り、応答を取り出す。
pub async fn terminal_request(
    connection: &sf_client::browser::BrowserConnection,
    body: sf_protocol::wire::TerminalRequest,
) -> Result<sf_protocol::wire::TerminalResponse, String> {
    let response = request(connection, sf_protocol::wire::RequestBody::Terminal(body)).await?;
    let sf_protocol::wire::ResponseBody::Terminal(response) = response else {
        return Err("Terminal の応答が不正です".into());
    };
    Ok(response)
}

const MAX_PRELOAD_BYTES: usize = 2 * 1024 * 1024;
