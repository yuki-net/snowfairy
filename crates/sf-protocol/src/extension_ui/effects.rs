//! 宣言パネルの操作が Client へ頼む作業環境の切り替え。
//!
//! JSON の形は SDK (`sf-ext-sdk`) と同じで、契約テストで往復を確かめる。

use serde_json::Value;

/// 作業環境の場所を解決する任意メソッド。params は `id` と `workspaceRoot`、
/// result は `{ "path": "<絶対 path>" }`。
pub const ENVIRONMENT_RESOLVE_METHOD: &str = "sf.environment.resolve";
/// 作業環境を破棄する任意メソッド。params は `id` と `workspaceRoot`。
pub const ENVIRONMENT_DISCARD_METHOD: &str = "sf.environment.discard";

/// `sf.environment.resolve` の result。
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ResolvedEnvironment {
    pub path: std::path::PathBuf,
}

/// 操作の result が `effects` に載せる依頼。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiEffect {
    /// この ID の環境を会話の作業対象にする。
    OpenEnvironment(String),
    /// Workspace 本体へ戻す。
    CloseEnvironment,
    /// Client の安全確認の後、`sf.environment.discard` を呼ぶ。
    DiscardEnvironment(String),
}

/// 操作の result から effects を読む。形の違う要素は無視する。
pub fn parse_effects(result: &Value) -> Vec<UiEffect> {
    result
        .get("effects")
        .and_then(Value::as_array)
        .map(|effects| {
            effects
                .iter()
                .filter_map(|effect| serde_json::from_value(effect.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}
