//! v2 拡張の宣言パネルを表示する Desktop / Web 共通の機能。
//!
//! 拡張は `sf.ui.describe` で宣言し、Host が提供元の名前空間に束縛してから配る。
//! 描画は共通の `PanelUi` 描画器 (`panel_ui_with_inputs`) で行い、入力欄は
//! `SearchInput` の Entity として持つ。確認と入力は共通ダイアログで受ける。

mod actions;
mod feature;
mod header;
mod view;

#[cfg(test)]
mod tests;

pub(crate) use feature::{V2PanelsEvent, V2PanelsFeature};
pub(crate) use header::PanelsHeader;

use sf_protocol::extension_ui::{ActivationCondition, FeatureDescriptor, UiContribution, UiSlot};

use crate::view::features::id;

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
            50,
        )
        .hidden_in_picker()
        .visible_when_workspace_open(),
    )
}
