use std::sync::{Arc, Mutex};

use gpui::{AppContext as _, TestAppContext};
use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::extension_ui::{
    DialogOutcome, DialogResult, DialogValues, HostPanel, PanelUi, PanelsActionOutcome,
    PanelsConnection, PanelsFuture, UiAction, UiActionEvent, UiBinding, UiButton, UiNode, UiNodeId,
    UiNodeKind, UiState,
};
use sf_workspace::client_state::PanelsSession;

use super::state::PanelKey;
use super::*;

const EXTENSION: &str = "dev.example.git";
const BUTTON: &str = "dev.example.git.commit";

#[derive(Default)]
struct Fixture {
    calls: Mutex<Vec<(String, Option<String>, bool)>>,
}

impl PanelsConnection for Fixture {
    fn list(&self, _: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>> {
        Box::pin(async { Ok(vec![panel()]) })
    }

    fn action(
        &self,
        _: Option<&WorkspaceId>,
        _: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> PanelsFuture<PanelsActionOutcome> {
        self.calls.lock().unwrap().push((
            event.action.as_str().to_owned(),
            event.value.clone(),
            confirmed,
        ));
        Box::pin(async {
            Ok(PanelsActionOutcome::Called(serde_json::json!({
                "effects": [{ "open_environment": "tree-1" }]
            })))
        })
    }
}

fn panel() -> HostPanel {
    let button = UiNode::new(
        UiNodeId::new(BUTTON),
        UiNodeKind::Button(UiButton {
            label: UiBinding::text("Commit"),
            action: UiAction::new(BUTTON),
            primary: false,
            item: None,
            confirm: None,
            prompt: Some("Commit message".to_owned()),
        }),
    );
    HostPanel {
        extension_id: EXTENSION.to_owned(),
        panel: PanelUi::new(button),
        state: UiState::new(),
        title: Some("Git".to_owned()),
        header: false,
        refresh_after_ms: Some(2000),
    }
}

#[test]
fn descriptor_opens_a_tool_dock_view_for_workspaces() {
    let descriptor = descriptor();
    assert_eq!(
        descriptor.id.as_str(),
        crate::ui::features::id::FEATURE_V2_PANELS
    );
    let views: Vec<_> = descriptor
        .contributions
        .iter()
        .filter_map(|contribution| contribution.view.as_ref())
        .collect();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].as_str(), crate::ui::features::id::VIEW_V2_PANELS);
}

#[gpui::test]
fn a_prompt_button_sends_the_entered_value_and_relays_effects(cx: &mut TestAppContext) {
    let fixture = Arc::new(Fixture::default());
    let feature = cx.new(|_| V2PanelsFeature::new(PanelsSession::new(fixture.clone())));
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = events.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&feature, move |_, event: &V2PanelsEvent, _| {
            recorded.lock().unwrap().push(event.clone());
        })
    });
    let workspace = WorkspaceId::new("workspace-1");
    feature.update(cx, |feature, cx| {
        feature.set_workspace(Some(workspace.clone()), cx)
    });
    cx.run_until_parked();

    let request_id = feature.update(cx, |feature, cx| {
        assert_eq!(feature.panels.len(), 1);
        let key = PanelKey::of(&feature.panels[0]);
        let event = UiActionEvent {
            node: UiNodeId::new(BUTTON),
            action: UiAction::new(BUTTON),
            item: None,
            value: None,
        };
        feature.on_panel_action(&key, event, cx);
        let dialog = feature.dialog().expect("the prompt opens a dialog");
        dialog.read(cx).request().id.clone()
    });
    assert!(fixture.calls.lock().unwrap().is_empty());

    let mut values = DialogValues::new();
    values.insert("value", " first commit ");
    feature.update(cx, |feature, cx| {
        feature.finish_dialog(
            &DialogResult {
                request_id,
                outcome: DialogOutcome::Confirmed(values),
            },
            cx,
        )
    });
    cx.run_until_parked();

    assert_eq!(
        *fixture.calls.lock().unwrap(),
        vec![(BUTTON.to_owned(), Some("first commit".to_owned()), true)]
    );
    assert_eq!(
        *events.lock().unwrap(),
        vec![V2PanelsEvent::Open {
            workspace,
            environment: PanelsSession::environment_id(EXTENSION, "tree-1"),
        }]
    );
}
