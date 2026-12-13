//! v2 拡張の宣言パネルを表示する Desktop 機能。
//!
//! 拡張は `sf.ui.describe` で宣言し、Host が提供元の名前空間に束縛してから配る。
//! 描画は共通の `PanelUi` 描画器 (`panel_ui_with_inputs`) で行い、入力欄は
//! `SearchInput` の Entity として持つ。破壊的操作は共通ダイアログで確認する。

mod state;
mod view;

pub(crate) use state::PanelsWorker;

use gpui::Entity;
use sf_protocol::extension_ui::{ActivationCondition, FeatureDescriptor, UiContribution, UiSlot};

use crate::ui::client_adapter::ClientWorker;
use sf_ui_kit::components::PanelDialog;

use crate::ui::features::id;

pub(crate) struct V2PanelsFeature {
    worker: ClientWorker<PanelsWorker>,
    panels: Vec<state::PanelViewState>,
    busy: bool,
    visible: bool,
    workspace: Option<sf_protocol::editor_core::WorkspaceId>,
    /// Workspace を切り替えるたびに進める。非同期待ちの結果を世代で選り分ける。
    generation: u64,
    /// パネルが 1 件も無いときにも出す取得エラー。
    fetch_error: Option<String>,
    pending: Option<state::PendingAction>,
    dialog: Option<Entity<PanelDialog>>,
    _dialog_subscription: Option<gpui::Subscription>,
}

pub(crate) fn descriptor() -> FeatureDescriptor {
    FeatureDescriptor::bundled(
        id::FEATURE_V2_PANELS,
        [ActivationCondition::OnWorkspaceOpen],
    )
    .contributes(
        UiContribution::view(
            id::VIEW_V2_PANELS,
            UiSlot::ToolDock,
            "view.v2-panels",
            "extensions",
            60,
        )
        .visible_when_workspace_open(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_opens_a_tool_dock_view_for_workspaces() {
        let descriptor = descriptor();
        assert_eq!(descriptor.id.as_str(), id::FEATURE_V2_PANELS);
        let views: Vec<_> = descriptor
            .contributions
            .iter()
            .filter_map(|contribution| contribution.view.as_ref())
            .collect();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].as_str(), id::VIEW_V2_PANELS);
    }
}
