//! v2 拡張の宣言パネルを運ぶ接続。
//!
//! 描画は Desktop / Web 共通の `PanelUi` 描画器が行い、ここは宣言の取得と操作の
//! 往復だけを扱う。`PanelUi` の中身は拡張が宣言し、Host が提供元の名前空間に
//! 束縛してから配る。

use std::fmt;

use super::{PanelUi, UiActionEvent, UiState};
use crate::editor_core::WorkspaceId;

/// 1 つの拡張の宣言パネル。
#[derive(Clone, Debug, PartialEq)]
pub struct HostPanel {
    pub extension_id: String,
    pub panel: PanelUi,
    /// `UiBinding` の解決に使う初期状態。
    pub state: UiState,
}

/// パネル操作の結果。
#[derive(Clone, Debug, PartialEq)]
pub enum PanelsActionOutcome {
    /// 拡張が応答を返した。
    Called(serde_json::Value),
    /// 破壊的操作の確認が必要。確認後に `confirmed` で再送する。
    NeedsConfirmation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelsErrorKind {
    /// 宣言の取得・検証に失敗した。
    Unavailable,
    /// 未知の拡張・操作、または名前空間の外。
    NotOwned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelsError {
    kind: PanelsErrorKind,
    message: String,
}

impl PanelsError {
    pub fn new(kind: PanelsErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn kind(&self) -> PanelsErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for PanelsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for PanelsError {}

/// 接続先から宣言パネルを取得し、操作を送る。Desktop と Web が共有する。
pub trait PanelsConnection: Send + Sync {
    /// 接続中の v2 拡張の宣言パネルをすべて返す。`workspace` は表示中の Workspace。
    fn list(&self, workspace: Option<&WorkspaceId>) -> Result<Vec<HostPanel>, PanelsError>;

    /// パネル操作を拡張の独自メソッドへ送る。`extension_id` はパネルの提供元。
    fn action(
        &self,
        workspace: Option<&WorkspaceId>,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> Result<PanelsActionOutcome, PanelsError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_ui::UiNodeId;

    struct Unavailable;

    impl PanelsConnection for Unavailable {
        fn list(&self, _workspace: Option<&WorkspaceId>) -> Result<Vec<HostPanel>, PanelsError> {
            Err(PanelsError::new(
                PanelsErrorKind::Unavailable,
                "panels are unavailable",
            ))
        }

        fn action(
            &self,
            _workspace: Option<&WorkspaceId>,
            _extension_id: &str,
            _event: &UiActionEvent,
            _confirmed: bool,
        ) -> Result<PanelsActionOutcome, PanelsError> {
            Err(PanelsError::new(
                PanelsErrorKind::NotOwned,
                "unknown action",
            ))
        }
    }

    #[test]
    fn errors_carry_their_kind_and_message() {
        let connection = Unavailable;
        let error = connection.list(None).unwrap_err();
        assert_eq!(error.kind(), PanelsErrorKind::Unavailable);
        assert_eq!(format!("{error}"), "panels are unavailable");
        let event = UiActionEvent {
            node: UiNodeId::new("dev.example.ui.run"),
            action: crate::extension_ui::UiAction::new("dev.example.ui.run"),
            item: None,
            value: None,
        };
        let error = connection
            .action(None, "dev.example.ui", &event, false)
            .unwrap_err();
        assert_eq!(error.kind(), PanelsErrorKind::NotOwned);
    }
}
