//! 隔離したWorkspaceでNative Windowの寿命・所属・共有状態を検証する。
use super::*;

struct SmokeFailConversation;

type SmokeSavedConversation = Option<sf_workspace::client_state::ConversationState>;

struct SmokeRecordingConversation {
    inner: std::sync::Arc<dyn sf_workspace::client_state::ConversationRepository>,
    saved: std::sync::Arc<std::sync::Mutex<SmokeSavedConversation>>,
}

impl sf_workspace::client_state::ConversationRepository for SmokeRecordingConversation {
    fn load(
        &self,
    ) -> Result<sf_workspace::client_state::ConversationState, sf_protocol::workspace::WorkspaceError>
    {
        self.inner.load()
    }

    fn save(
        &self,
        expected: &sf_workspace::client_state::ConversationState,
        projects: &[sf_workspace::client_state::Project],
        records: &[sf_workspace::client_state::ConversationRecord],
        active: &sf_protocol::editor_core::ConversationId,
    ) -> Result<(), sf_protocol::workspace::WorkspaceError> {
        self.inner.save(expected, projects, records, active)?;
        *self.saved.lock().unwrap() =
            Some((projects.to_vec(), records.to_vec(), Some(active.clone())));
        Ok(())
    }
}

impl sf_workspace::client_state::ConversationRepository for SmokeFailConversation {
    fn load(
        &self,
    ) -> Result<sf_workspace::client_state::ConversationState, sf_protocol::workspace::WorkspaceError>
    {
        Ok(Default::default())
    }

    fn save(
        &self,
        _: &sf_workspace::client_state::ConversationState,
        _: &[sf_workspace::client_state::Project],
        _: &[sf_workspace::client_state::ConversationRecord],
        _: &sf_protocol::editor_core::ConversationId,
    ) -> Result<(), sf_protocol::workspace::WorkspaceError> {
        Err(sf_protocol::workspace::WorkspaceError::new(
            "smoke view persistence failure",
        ))
    }
}

include!("part1.rs");
