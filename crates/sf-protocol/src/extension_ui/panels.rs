//! v2 拡張の宣言パネルを運ぶ接続。
//!
//! 描画は Desktop / Web 共通の `PanelUi` 描画器が行い、ここは宣言の取得と操作の
//! 往復だけを扱う。`PanelUi` の中身は拡張が宣言し、Host が提供元の名前空間に
//! 束縛してから配る。

use std::{fmt, future::Future, pin::Pin};

use super::{PanelUi, UiActionEvent, UiState};
use crate::editor_core::WorkspaceId;

/// 1 つの拡張の宣言パネル。
#[derive(Clone, Debug, PartialEq)]
pub struct HostPanel {
    pub extension_id: String,
    pub panel: PanelUi,
    /// `UiBinding` の解決に使う初期状態。
    pub state: UiState,
    pub title: Option<String>,
    /// 上部バーの入口から開くパネルか。
    pub header: bool,
    pub refresh_after_ms: Option<u64>,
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

/// 接続の応答。Desktop は worker thread で、Web はブラウザーの event loop で待つ。
#[cfg(not(target_family = "wasm"))]
pub type PanelsFuture<T> = Pin<Box<dyn Future<Output = Result<T, PanelsError>> + Send>>;
#[cfg(target_family = "wasm")]
pub type PanelsFuture<T> = Pin<Box<dyn Future<Output = Result<T, PanelsError>>>>;

/// 接続先から宣言パネルを取得し、操作を送る。Desktop と Web が共有する。
pub trait PanelsConnection: Send + Sync {
    /// 接続中の v2 拡張の宣言パネルをすべて返す。`workspace` は表示中の Workspace。
    fn list(&self, workspace: Option<&WorkspaceId>) -> PanelsFuture<Vec<HostPanel>>;

    /// パネル操作を拡張の独自メソッドへ送る。`extension_id` はパネルの提供元。
    fn action(
        &self,
        workspace: Option<&WorkspaceId>,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> PanelsFuture<PanelsActionOutcome>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_carry_their_kind_and_message() {
        let error = PanelsError::new(PanelsErrorKind::Unavailable, "panels are unavailable");
        assert_eq!(error.kind(), PanelsErrorKind::Unavailable);
        assert_eq!(format!("{error}"), "panels are unavailable");
    }
}
