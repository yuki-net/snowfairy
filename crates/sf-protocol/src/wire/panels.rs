//! v2 拡張の宣言 UI の取得と操作。
//!
//! 要求は Workspace を持たない。Host は接続の Workspace を `workspaceRoot` として拡張へ
//! 渡すため、Client は path を送らない。拡張は `sf.ui.describe` で
//! 宣言し、描画は Desktop / Web 共通の `PanelUi` 描画器が行う。操作は拡張の独自
//! メソッド（`<拡張ID>.*`）へ送り、効果が `destructive` の場合は確認を挟む。

use serde::{Deserialize, Serialize};

use crate::extension_ui::{PanelUi, UiState};

/// 宣言パネルの一覧要求。Host 全体の読み取り。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostV2PanelsListRequest {}

/// 1 つの拡張の宣言パネル。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostV2Panel {
    /// 提供元の拡張 ID。アクションの名前空間の所有者。
    pub extension_id: String,
    pub panel: PanelUi,
    /// `UiBinding` の解決に使う初期状態。
    pub state: UiState,
    /// 切り替え表示や入口に使う名前。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 上部バーの入口から開くパネルか。
    #[serde(default)]
    pub header: bool,
    /// 表示中の Client が取り直すまでの間隔。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_after_ms: Option<u64>,
}

/// 宣言パネルの一覧応答。宣言の取得に失敗した拡張は載せない。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HostV2PanelsListResponse {
    #[serde(default)]
    pub panels: Vec<HostV2Panel>,
}

/// パネル操作の実行要求。`UiActionEvent` に対応する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostV2PanelsActionRequest {
    pub extension_id: String,
    pub action: String,
    pub node: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// `destructive` の確認を済ませた再送か。
    #[serde(default)]
    pub confirmed: bool,
}

/// パネル操作の応答。確認が必要な場合は `needs_confirmation` だけを返す。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostV2PanelsActionResponse {
    pub needs_confirmation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
}
