//! State 診断の bounded in-memory store。
//!
//! Snapshot の履歴を保持し、Watch 機能で変更履歴を追跡する。

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::SystemTime;

use gpui::{App, Global};

use super::snapshot::{DesktopStateSnapshot, StateNode};

const WATCH_HISTORY_MAX: usize = 500;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct WatchEvent {
    pub(crate) occurred_at: SystemTime,
    pub(crate) path: String,
    pub(crate) old_value: String,
    pub(crate) new_value: String,
}

#[derive(Default)]
pub(crate) struct StateStore {
    inner: Mutex<StateStoreInner>,
}

#[derive(Default)]
struct StateStoreInner {
    current: Option<DesktopStateSnapshot>,
    watch_enabled: bool,
    watch_history: VecDeque<WatchEvent>,
}

impl Global for StateStore {}

pub(crate) fn init(cx: &mut App) {
    cx.set_global(StateStore::default());
}

pub(crate) fn store(cx: &App) -> &StateStore {
    cx.global::<StateStore>()
}

include!("state_store_methods.rs");
