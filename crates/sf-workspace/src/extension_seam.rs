//! 外部拡張の Client 実装と本体 UI の継ぎ目。
//!
//! 本体は拡張の crate 型を知らず、拡張は本体の Feature 型を知らない。拡張は
//! Feature の宣言・画面・購読を受け取り、本体は Workspace の判断と Worktree 取得・
//! 追加入力の受け口を提供する。
//!
//! `sf-app-extensions` が `sf-app` へ依存すると crate 循環になるため、この継ぎ目は
//! 共有土台である `sf-workspace` が持つ。

use std::sync::Arc;

use gpui::{AnyView, App, Window};
use sf_protocol::editor_core::{TaskId, WorkspaceId};
use sf_protocol::extension_ui::{FeatureDescriptor, ViewId};

/// 拡張から本体への要求。拡張の callback ではなく、本体が実行できる操作だけを型で表す。
pub trait ExtensionActions {
    /// 指定した Worktree を会話の操作対象にする。`None` は Workspace root へ戻す。
    fn open_worktree(
        &self,
        workspace: &WorkspaceId,
        worktree: Option<&TaskId>,
        window: &mut Window,
        cx: &mut App,
    );

    /// Worktree を破棄する前に、会話の操作対象を戻す。
    fn discard_worktree(
        &self,
        workspace: &WorkspaceId,
        worktree: &TaskId,
        window: &mut Window,
        cx: &mut App,
    );

    /// 追加入力を求める。確定時の処理は拡張が持つ。
    fn request_input(&self, input: ExtensionInput, window: &mut Window, cx: &mut App);
}

/// 追加入力の確定時に行う処理。
type Submit = dyn FnMut(&str, &mut Window, &mut App);

/// 拡張が本体へ求める追加入力。確定すると拡張自身の処理を呼ぶ。
pub struct ExtensionInput {
    title: String,
    submit: Box<Submit>,
}

impl ExtensionInput {
    pub fn new(
        title: impl Into<String>,
        submit: impl FnMut(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            submit: Box::new(submit),
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn submit(&mut self, text: &str, window: &mut Window, cx: &mut App) {
        (self.submit)(text, window, cx);
    }
}

/// 拡張が Shell へ渡す画面。
pub struct ExtensionViews {
    pub views: Vec<(ViewId, AnyView)>,
    /// バーへ出す追加の画面（Branch 選択など）。
    pub picker: Option<AnyView>,
}

/// 外部拡張の Client 実装。Composition Root が構築して `DesktopServices` へ渡す。
pub trait ClientExtension {
    /// 提供する Feature の宣言。
    fn descriptor(&self) -> FeatureDescriptor;

    /// 画面と購読を作る。`actions` は本体の操作を呼ぶためのハンドル。
    fn build(
        &mut self,
        actions: Arc<dyn ExtensionActions>,
        window: &mut Window,
        cx: &mut App,
    ) -> ExtensionViews;

    /// Workspace と表示名の変化を反映する。
    fn set_workspace(&mut self, workspace: Option<WorkspaceId>, label: String, cx: &mut App);

    /// Worktree の作業環境を解決する port。持たない拡張は `None`。
    fn worktree_environments(&self) -> Option<Arc<dyn crate::client_state::WorktreeEnvironments>> {
        None
    }
}
