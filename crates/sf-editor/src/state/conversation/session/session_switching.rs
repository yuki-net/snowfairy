use super::*;

impl ConversationSession {
    pub fn create(
        &mut self,
        editor: &mut EditorSession,
        view: ConversationViewState,
    ) -> Result<ConversationId, WorkspaceError> {
        let previous = self.clone();
        let id = new_conversation_id()?;
        if self.records.iter().any(|record| record.id == id) {
            return Err(WorkspaceError::new("Conversation IDが重複しました"));
        }
        self.next_id += 1;
        self.records.push(ConversationRecord {
            id: id.clone(),
            title: format!("Conversation {}", self.records.len() + 1),
            workspace: editor.snapshot(),
            view,
            terminals: Vec::new(),
            sub_root: None,
            active_worktree: None,
            source_role: SourceRole::Primary,
            other_workspace: None,
            other_terminals: Vec::new(),
            parked_sources: Vec::new(),
        });
        self.active = id.clone();
        if let Err(error) = self.save(editor) {
            *self = previous;
            return Err(error);
        }
        Ok(self.active.clone())
    }

    pub fn switch(
        &mut self,
        id: &ConversationId,
        editor: &mut EditorSession,
    ) -> Result<ConversationViewState, WorkspaceError> {
        let record = self
            .records
            .iter()
            .find(|record| &record.id == id)
            .cloned()
            .ok_or_else(|| WorkspaceError::new("Conversation が見つかりません"))?;
        self.transaction(editor, |session, editor| {
            editor.restore_snapshot(record.workspace)?;
            session.active = id.clone();
            session.save(editor)?;
            Ok(record.view)
        })
    }

    pub fn repository(&self) -> Arc<dyn ConversationRepository> {
        self.repository.clone()
    }

    pub(in crate::state::conversation) fn validate_source(
        editor: &EditorSession,
        root: &Path,
    ) -> Result<WorkspaceId, WorkspaceError> {
        let id = editor
            .document_connection
            .workspace(root)
            .map_err(|error| WorkspaceError::new(error.to_string()))?;
        // 開けることの確認だけなので、root の 1 階層だけを取得する。
        editor.repository.list_child_entries(root, None)?;
        Ok(id)
    }
}
