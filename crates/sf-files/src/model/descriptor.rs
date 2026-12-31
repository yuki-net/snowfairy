//! ファイルツリーと Resource Manager の宣言。

use crate::id;
use sf_protocol::extension_ui::{
    ActivationCondition, FeatureDescriptor, UiContribution, UiSlot, ViewId,
};

/// Resource Manager のパネル宣言の ID。
pub const RESOURCES_PANEL_ID: &str = "snowfairy.core.resources.panel";

pub fn files_descriptor() -> FeatureDescriptor {
    FeatureDescriptor::bundled(id::FEATURE_FILES, [ActivationCondition::OnWorkspaceOpen])
        .contributes(UiContribution::view(
            id::VIEW_FILES,
            UiSlot::ToolDock,
            "view.files",
            "files",
            10,
        ))
        .requires("workspace.files.read")
}

pub fn resource_descriptor() -> FeatureDescriptor {
    FeatureDescriptor::bundled(
        id::FEATURE_RESOURCES,
        [ActivationCondition::OnView(ViewId::new(id::VIEW_RESOURCES))],
    )
    .contributes(
        UiContribution::view(
            id::VIEW_RESOURCES,
            UiSlot::BottomDock,
            "view.resources",
            "problems",
            40,
        )
        .hidden_in_picker()
        .with_panel_ui(RESOURCES_PANEL_ID),
    )
    .requires("workspace.process.read")
}
