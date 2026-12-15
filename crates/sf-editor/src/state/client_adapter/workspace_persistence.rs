impl DocumentClient {
    /// Workspace の選択ダイアログを開く。UI 側は `WorkspaceDialog` を直接呼ばない。
    pub fn choose_workspace_path(&self) -> Option<std::path::PathBuf> {
        self.editor.file_dialog().choose_workspace_path()
    }

    /// Workbenchの表示変更を、debounceされたローカル保存を待たずに共有先へ通知する。
    pub fn publish_workbench(&mut self, view: ConversationViewState) -> Result<(), String> {
        self.conversation
            .publish_workbench(&self.editor, view)
            .map_err(|error| error.to_string())
    }

    pub fn persist_view(&mut self, view: PersistedView) -> Result<(), String> {
        let epoch = self.edit_chain.epoch();
        let recovered = self.edit_chain.apply(epoch, || Ok(())).is_err();
        if recovered {
            let text = view.input.as_deref().ok_or("復旧する入力がありません")?;
            self.editor
                .recover_draft(text)
                .map_err(|error| error.to_string())?;
            self.edit_chain.restart();
        }
        if let Some((id, selection, cursor, scroll_x, scroll_y)) = view.document
            && (recovered || self.editor.select_document_for_operation(&id))
        {
            self.editor
                .update_active_view(selection, cursor, scroll_x, scroll_y);
        }
        if self.editor.workspace_root().is_none() && self.editor.tabs().is_empty() {
            return Ok(());
        }
        // 読み戻せなかった Terminal は `None` のまま渡し、保存済みの一覧を保つ。
        let terminals = if view.terminal_owner.is_some() {
            view.terminals.as_deref()
        } else {
            None
        };
        self.conversation
            .capture_bound(
                &mut self.editor,
                view.layout,
                view.terminal_owner.as_ref(),
                terminals,
            )
            .map_err(|error| error.to_string())
    }
}

#[cfg(any(test, feature = "testing"))]
pub mod fixture;
#[cfg(test)]
mod tests;
