//! v2 拡張の宣言パネルを Desktop / Web で共有する Session。
//!
//! 描画は共通の `PanelUi` 描画器が行い、ここは宣言の保持と操作の往復だけを持つ。

use std::sync::Arc;

use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::extension_ui::{
    HostPanel, PanelsActionOutcome, PanelsConnection, PanelsError, UiActionEvent,
};

/// 宣言パネルの保持と操作。接続の寿命は呼び出し側が持つ。
#[derive(Clone)]
pub struct PanelsSession {
    connection: Arc<dyn PanelsConnection>,
    panels: Vec<HostPanel>,
    error: Option<String>,
}

impl PanelsSession {
    pub fn new(connection: Arc<dyn PanelsConnection>) -> Self {
        Self {
            connection,
            panels: Vec::new(),
            error: None,
        }
    }

    /// 接続が無い target 用。
    pub fn unavailable() -> Self {
        Self::new(Arc::new(UnavailableConnection))
    }

    pub fn panels(&self) -> &[HostPanel] {
        &self.panels
    }

    /// 直前の取得・操作に失敗した理由。
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// 宣言を取り直す。失敗時は直前の宣言を保持する。
    pub fn refresh(&mut self, workspace: Option<&WorkspaceId>) -> bool {
        match self.connection.list(workspace) {
            Ok(panels) => {
                let changed = panels != self.panels;
                self.panels = panels;
                self.error = None;
                changed
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }

    /// パネル操作を送る。確認が必要な場合は `NeedsConfirmation` が返る。
    pub fn act(
        &mut self,
        workspace: Option<&WorkspaceId>,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> Result<PanelsActionOutcome, String> {
        match self
            .connection
            .action(workspace, extension_id, event, confirmed)
        {
            Ok(outcome) => {
                self.error = None;
                Ok(outcome)
            }
            Err(error) => {
                self.error = Some(error.to_string());
                Err(error.to_string())
            }
        }
    }
}

struct UnavailableConnection;

impl PanelsConnection for UnavailableConnection {
    fn list(&self, _workspace: Option<&WorkspaceId>) -> Result<Vec<HostPanel>, PanelsError> {
        Ok(Vec::new())
    }

    fn action(
        &self,
        _workspace: Option<&WorkspaceId>,
        _extension_id: &str,
        _event: &UiActionEvent,
        _confirmed: bool,
    ) -> Result<PanelsActionOutcome, PanelsError> {
        Err(PanelsError::new(
            sf_protocol::extension_ui::PanelsErrorKind::NotOwned,
            "panels are unavailable for this connection",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_protocol::extension_ui::{PanelUi, UiAction, UiBinding, UiButton, UiNode, UiNodeId};
    use std::sync::Mutex;

    struct Fixture {
        panels: Vec<HostPanel>,
        actions: Mutex<Vec<(String, String, bool)>>,
    }

    impl PanelsConnection for Fixture {
        fn list(&self, _workspace: Option<&WorkspaceId>) -> Result<Vec<HostPanel>, PanelsError> {
            Ok(self.panels.clone())
        }

        fn action(
            &self,
            _workspace: Option<&WorkspaceId>,
            extension_id: &str,
            event: &UiActionEvent,
            confirmed: bool,
        ) -> Result<PanelsActionOutcome, PanelsError> {
            self.actions.lock().unwrap().push((
                extension_id.to_owned(),
                event.action.as_str().to_owned(),
                confirmed,
            ));
            Ok(PanelsActionOutcome::Called(
                serde_json::json!({ "ok": true }),
            ))
        }
    }

    fn panel() -> HostPanel {
        let button = UiNode::new(
            UiNodeId::new("dev.example.ui.run"),
            sf_protocol::extension_ui::UiNodeKind::Button(UiButton {
                label: UiBinding::text("Run"),
                action: UiAction::new("dev.example.ui.run"),
                primary: false,
            }),
        );
        HostPanel {
            extension_id: "dev.example.ui".to_owned(),
            panel: PanelUi::new(button),
            state: sf_protocol::extension_ui::UiState::new(),
        }
    }

    fn event() -> UiActionEvent {
        UiActionEvent {
            node: UiNodeId::new("dev.example.ui.run"),
            action: UiAction::new("dev.example.ui.run"),
            item: None,
            value: None,
        }
    }

    #[test]
    fn refresh_keeps_the_previous_panels_on_failure() {
        struct Failing;
        impl PanelsConnection for Failing {
            fn list(
                &self,
                _workspace: Option<&WorkspaceId>,
            ) -> Result<Vec<HostPanel>, PanelsError> {
                Err(PanelsError::new(
                    sf_protocol::extension_ui::PanelsErrorKind::Unavailable,
                    "host is gone",
                ))
            }

            fn action(
                &self,
                _workspace: Option<&WorkspaceId>,
                _extension_id: &str,
                _event: &UiActionEvent,
                _confirmed: bool,
            ) -> Result<PanelsActionOutcome, PanelsError> {
                unreachable!()
            }
        }
        let mut session = PanelsSession::new(Arc::new(Fixture {
            panels: vec![panel()],
            actions: Mutex::new(Vec::new()),
        }));
        assert!(session.refresh(None));
        assert_eq!(session.panels().len(), 1);
        assert!(session.error().is_none());

        // 接続を差し替えて失敗させても、直前の宣言は残る。
        let failing = PanelsSession {
            connection: Arc::new(Failing),
            panels: session.panels().to_vec(),
            error: None,
        };
        let mut failing = failing;
        assert!(!failing.refresh(None));
        assert_eq!(failing.panels().len(), 1);
        assert_eq!(failing.error(), Some("host is gone"));
    }

    #[test]
    fn actions_forward_the_owner_and_confirmation() {
        let fixture = Arc::new(Fixture {
            panels: Vec::new(),
            actions: Mutex::new(Vec::new()),
        });
        let mut session = PanelsSession::new(fixture.clone());
        let outcome = session.act(None, "dev.example.ui", &event(), true).unwrap();
        assert!(matches!(outcome, PanelsActionOutcome::Called(_)));
        assert_eq!(
            *fixture.actions.lock().unwrap(),
            vec![(
                "dev.example.ui".to_owned(),
                "dev.example.ui.run".to_owned(),
                true
            )]
        );
        assert!(session.error().is_none());
    }
}
