use crate::view::features::id;
use sf_protocol::extension_ui::{FeatureDescriptor, UiContribution, UiSlot};

mod state;

pub(crate) use state::{ConversationEvent, ConversationFeature};

pub(crate) fn descriptor() -> FeatureDescriptor {
    FeatureDescriptor::core(id::FEATURE_CONVERSATION).contributes(UiContribution::view(
        id::VIEW_PROJECT_TASKS,
        UiSlot::ToolDock,
        "view.projects",
        "history",
        5,
    ))
}
