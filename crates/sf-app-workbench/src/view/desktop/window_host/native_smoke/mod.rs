//! 隔離したWorkspaceでNative Windowの寿命・所属・共有状態を検証する。
use super::*;

struct SmokeFailConversation;

type SmokeSavedConversation = Option<sf_app_core::state::ConversationState>;

struct SmokeRecordingConversation {
    inner: std::sync::Arc<dyn sf_app_core::state::ConversationRepository>,
    saved: std::sync::Arc<std::sync::Mutex<SmokeSavedConversation>>,
}

impl sf_app_core::state::ConversationRepository for SmokeRecordingConversation {
    fn load(
        &self,
    ) -> Result<sf_app_core::state::ConversationState, sf_protocol::workspace::WorkspaceError> {
        self.inner.load()
    }

    fn save(
        &self,
        expected: &sf_app_core::state::ConversationState,
        projects: &[sf_app_core::state::Project],
        records: &[sf_app_core::state::ConversationRecord],
        active: &sf_protocol::ids::ConversationId,
    ) -> Result<(), sf_protocol::workspace::WorkspaceError> {
        self.inner.save(expected, projects, records, active)?;
        *self.saved.lock().unwrap() =
            Some((projects.to_vec(), records.to_vec(), Some(active.clone())));
        Ok(())
    }
}

impl sf_app_core::state::ConversationRepository for SmokeFailConversation {
    fn load(
        &self,
    ) -> Result<sf_app_core::state::ConversationState, sf_protocol::workspace::WorkspaceError> {
        Ok(Default::default())
    }

    fn save(
        &self,
        _: &sf_app_core::state::ConversationState,
        _: &[sf_app_core::state::Project],
        _: &[sf_app_core::state::ConversationRecord],
        _: &sf_protocol::ids::ConversationId,
    ) -> Result<(), sf_protocol::workspace::WorkspaceError> {
        Err(sf_protocol::workspace::WorkspaceError::new(
            "smoke view persistence failure",
        ))
    }
}

mod conversation;
mod panels;
mod persistence;
mod smoke_drag;
mod smoke_run;
pub(crate) use smoke_run::*;
mod support;

use conversation::{
    verify_conversation_switch_routes, verify_conversation_switch_with_detached_window,
};
use panels::verify_panel_layout_resize;
use persistence::verify_close_and_persistence;
#[cfg(target_os = "windows")]
use smoke_drag::{simulate_tab_drag, verify_drag_routes, verify_panel_drag_resize};
use support::wait_for;
