use super::*;
use crate::view::client_adapter::ClientWorker;
use crate::view::components::{Icon, IconName};
use gpui::{Context, div, px};
use sf_app_core::state::{HostDevice, WebAccessControl};
use sf_ui_kit::theme;
use std::sync::Arc;

/// 値のコピー操作。`operation` があれば値を直接コピーせず、その操作へ委ねる。
pub(super) struct WebValueCopy {
    pub(super) label: &'static str,
    pub(super) copied_label: &'static str,
    pub(super) operation: Option<WebOperation>,
}

#[derive(Clone)]
pub(super) enum WebOperation {
    Refresh,
    Invite,
    Revoke(String),
}

struct WebResult {
    devices: Result<Vec<HostDevice>, String>,
    addresses: Result<Vec<String>, String>,
    invitation: Option<zeroize::Zeroizing<String>>,
}

pub(super) struct WebState {
    pub(super) worker: ClientWorker<Arc<dyn WebAccessControl>>,
    pub(super) devices: Vec<HostDevice>,
    /// 招待リンクに入れられる接続先の候補。Host が返す。
    pub(super) addresses: Vec<String>,
    /// 候補のうち選ばれている 1 本。招待リンクにはこれだけを入れる。
    pub(super) selected: Option<String>,
    pub(super) open_addresses: bool,
    /// 直近に発行した招待リンク。再コピーのために保持する。
    pub(super) connection_url: Option<String>,
    pub(super) busy: bool,
    pub(super) generation: u64,
    pub(super) message: String,
}

mod web_page;
mod web_value_row;
