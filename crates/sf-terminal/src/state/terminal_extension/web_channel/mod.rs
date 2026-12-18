//! Web の認証済み接続を Terminal 専用 wire の薄い client として束ねる共有実装。
//!
//! wasm の adapter（sf-app-web-wasm の terminal adapter）と test の
//! fake wire から使う。出力は接続の event 購読に `terminal.output` として届くため、
//! この module は受け取った変化を投影へ適用し、差分が飛んだときだけ actor が
//! `attach` で取り直す。

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;

use futures_channel::mpsc;
use sf_protocol::terminal::{
    TerminalEvent, TerminalId, TerminalInput, TerminalProfileId, TerminalProfiles, TerminalSize,
    TerminalSnapshot, TerminalStatus,
};
use sf_protocol::wire::{
    TerminalRequest, TerminalResponse, WorkspaceId as ApiWorkspaceId, WorkspaceRelativePath,
};

use super::web_projection::Projection;

mod actor;

use actor::Actor;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Terminal 専用 wire への要求送信。wasm 実装は認証済み接続、test は fake。
pub trait WebTerminalWire {
    fn request(&self, request: TerminalRequest) -> BoxFuture<'_, Result<TerminalResponse, String>>;
    /// 接続自身の caller id。操作権 owner の判定に使う。
    fn caller_id(&self) -> Option<String>;
    /// 接続がまだ現在のものか。`false` なら actor は静かに終了する。
    fn is_current(&self) -> bool;
}

/// actor の起動と待機。wasm は `spawn_local` と gloo の timer、test は手動の executor。
#[derive(Clone)]
pub struct WebChannelDriver {
    pub spawn: Rc<dyn Fn(BoxFuture<'static, ()>)>,
    pub wait: Rc<dyn Fn(u32) -> BoxFuture<'static, ()>>,
}

pub struct WebChannelConfig {
    pub wire: Rc<dyn WebTerminalWire>,
    pub driver: WebChannelDriver,
    pub workspace_id: ApiWorkspaceId,
    /// wire の Workspace 相対 cwd を UI の仮想 root 配下の path へ戻す。
    pub display_root: PathBuf,
    /// Host が送った session 一覧の検査。不正なら discovery を更新しない。
    pub validate_sessions: fn(&[TerminalSnapshot]) -> Result<(), String>,
}

const MAX_TERMINALS: usize = 64;
const MAX_COLUMNS: u16 = 512;
const MAX_ROWS: u16 = 256;
const COMMAND_QUEUE: usize = 32;
const DISCOVERY_INTERVAL_MS: u32 = 2_000;

pub(super) enum WebCommand {
    Input(TerminalInput),
    Resize(TerminalSize),
    Claim,
    Release,
    Close,
    /// 差分が飛んだ画面を `attach` で取り直す。
    Resync,
}

pub(super) struct Entry {
    projection: Projection,
    commands: mpsc::Sender<WebCommand>,
    /// Host が払い出した ID。actor が開始・attach 後に設定する。
    pub(super) host_id: Option<String>,
}

pub(super) struct State {
    config: WebChannelConfig,
    entries: HashMap<String, Entry>,
    discovered: Vec<TerminalSnapshot>,
    profiles: Option<TerminalProfiles>,
    changes: Vec<mpsc::UnboundedSender<()>>,
    discovery_started: bool,
}

/// 現在の接続に紐づく Terminal channel。UI の同期 port から操作する。
pub struct WebTerminalChannel {
    state: Rc<RefCell<State>>,
}

pub(super) fn notify(state: &mut State) {
    state
        .changes
        .retain(|sender| sender.unbounded_send(()).is_ok());
}

pub(super) fn validate_size(size: &TerminalSize) -> Result<(), String> {
    if size.columns == 0 || size.rows == 0 || size.columns > MAX_COLUMNS || size.rows > MAX_ROWS {
        return Err("Terminal のサイズが不正です".into());
    }
    Ok(())
}

pub(super) fn validate_host_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 256 {
        return Err("Terminal session ID が不正です".into());
    }
    Ok(())
}

/// wire の Workspace 相対 cwd を UI の仮想 root 配下の path へ戻す。
fn display_path(root: &Path, cwd: Option<&WorkspaceRelativePath>) -> PathBuf {
    match cwd {
        Some(cwd) if !cwd.as_str().is_empty() && cwd.as_str() != "." => root.join(cwd.as_str()),
        _ => root.to_owned(),
    }
}

pub(super) fn display_snapshot(root: &Path, snapshot: TerminalSnapshot) -> TerminalSnapshot {
    let cwd = if snapshot.cwd.as_os_str().is_empty() {
        root.to_owned()
    } else {
        root.join(&snapshot.cwd)
    };
    TerminalSnapshot { cwd, ..snapshot }
}

mod channel_discovery;
#[cfg(test)]
mod tests;
