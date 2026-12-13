//! 拡張が頼む作業環境の切り替え。
//!
//! 拡張は切り替え先の ID だけを返す。何を保存し、どの会話を対象にするか、
//! 破棄してよいかは本体が決める。

use super::*;
use sf_protocol::editor_core::{TaskId, WorkspaceId};

impl DesktopRoot {
    pub(super) fn on_panels_event(&mut self, event: &V2PanelsEvent, cx: &mut Context<Self>) {
        match event.clone() {
            V2PanelsEvent::Open {
                workspace,
                environment,
            } => self.open_environment(workspace, Some(environment), cx),
            V2PanelsEvent::Close { workspace } => self.open_environment(workspace, None, cx),
            V2PanelsEvent::Discard {
                workspace,
                environment,
            } => self.discard_environment(workspace, environment, cx),
        }
    }

    /// 指定した作業環境を会話の操作対象にする。`None` は Workspace root へ戻す。
    fn open_environment(
        &mut self,
        workspace: WorkspaceId,
        environment: Option<TaskId>,
        cx: &mut Context<Self>,
    ) {
        let view = self.persisted_view(cx);
        self.editor.update(cx, |editor, cx| {
            editor.submit(
                false,
                move |client| {
                    if client.editor.workspace_id() != Some(&workspace) {
                        return Err("会話の操作対象が変わっています。選び直してください".into());
                    }
                    client.persist_view(view)?;
                    client
                        .conversation
                        .set_worktree(
                            &mut client.editor,
                            client.worktrees.as_deref(),
                            environment.as_ref(),
                        )
                        .map_err(|error| error.to_string())
                },
                cx,
            )
        });
    }

    /// 会話が使っていないことを確かめてから、作業環境を破棄する。
    fn discard_environment(
        &mut self,
        workspace: WorkspaceId,
        environment: TaskId,
        cx: &mut Context<Self>,
    ) {
        let view = self.persisted_view(cx);
        self.editor.update(cx, |editor, cx| {
            editor.submit(
                false,
                move |client| {
                    if client.editor.workspace_id() != Some(&workspace) {
                        return Err("Worktreeの操作対象が変わっています".into());
                    }
                    client.persist_view(view)?;
                    client
                        .conversation
                        .discard_worktree(
                            &mut client.editor,
                            client.worktrees.as_deref(),
                            &environment,
                        )
                        .map_err(|error| error.to_string())
                },
                cx,
            )
        });
    }
}
