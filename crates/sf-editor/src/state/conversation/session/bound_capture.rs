use super::*;

impl ConversationSession {
    /// 表示中Terminalの参照はEditorの会話へ移さず、実際の所有会話に保存します。
    pub fn capture_bound(
        &mut self,
        editor: &mut EditorSession,
        view: ConversationViewState,
        terminal_owner: Option<&ConversationId>,
        terminals: Option<&[RestoredTerminal]>,
    ) -> Result<(), WorkspaceError> {
        if let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.id == self.active)
        {
            let workspace = editor.snapshot();
            if record.active_root() != workspace.root.as_deref() {
                return Err(WorkspaceError::new(
                    "会話の操作対象が変わっています。Projectの会話を選び直してください",
                ));
            }
            record.workspace = workspace;
            record.view = view;
        }
        if let Some(terminals) = terminals
            && let Some(record) = self
                .records
                .iter_mut()
                .find(|record| Some(&record.id) == terminal_owner)
        {
            // 画面全体を持たない保存用の値なので、そのまま複製する。
            record.terminals = terminals.to_vec();
        }
        self.save(editor)
    }
}
