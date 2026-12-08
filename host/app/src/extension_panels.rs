//! v2 拡張の宣言 UI と既存 `PanelUi` の接続。
//!
//! 拡張はパネルの中身だけを `sf.ui.describe` で JSON 宣言し、描画は Desktop / Web
//! 共通の `PanelUi` 描画器が行う。Host は受け取った宣言を `PanelUi::validate(owner)`
//! で提供元の名前空間に束縛してから配り、名前空間の外れた宣言はここで落とす。
//! ボタン押下などの操作は `<拡張ID>.*` の独自メソッドへ送り、効果が `destructive`
//! の場合は呼び出し前に確認を求める（効果は `sf.lifecycle.init` の宣言から読む）。

use protocol_extension_api::v2::{
    method::{MethodEffect, MethodScope, MethodSpec},
    ui,
};
use protocol_types::extension_ui::{PanelUi, UiActionEvent};
use serde_json::Value;

use super::extension_targets::TargetTransport;

/// 未確認の破壊的操作。Client はダイアログで確認してから `confirmed` で再送する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedsConfirmation {
    pub action: String,
}

/// アクション実行の結果。
#[derive(Clone, Debug, PartialEq)]
pub enum ActionOutcome {
    Called(Value),
    NeedsConfirmation(NeedsConfirmation),
}

/// `sf.ui.describe` で宣言を受け取り、`PanelUi` として検証する。
pub fn fetch_panels(
    transport: &mut dyn TargetTransport,
    extension_id: &str,
) -> Result<Vec<PanelUi>, String> {
    let result = transport.call(ui::DESCRIBE_METHOD, serde_json::json!({}))?;
    let described = ui::parse_describe_result(&result).map_err(|error| error.to_string())?;
    let mut panels = Vec::with_capacity(described.panels.len());
    for panel in &described.panels {
        let panel: PanelUi = serde_json::from_value(panel.clone())
            .map_err(|error| format!("ui panel is not a PanelUi: {error}"))?;
        panel
            .validate(extension_id)
            .map_err(|error| format!("ui panel is not owned by {extension_id}: {error}"))?;
        panels.push(panel);
    }
    Ok(panels)
}

/// 操作イベントを拡張の独自メソッドへ送る。
///
/// `methods` は `sf.lifecycle.init` で受けた独自メソッド宣言で、効果の参照元になる。
/// `destructive` は `confirmed` が真のときだけ送り、それ以外は確認要求を返す。
pub fn invoke_action(
    transport: &mut dyn TargetTransport,
    methods: &[MethodSpec],
    extension_id: &str,
    event: &UiActionEvent,
    value: Option<&str>,
    confirmed: bool,
) -> Result<ActionOutcome, String> {
    let action = event.action.as_str();
    let scope = MethodScope::extension(extension_id)
        .map_err(|error| format!("invalid extension id: {error}"))?;
    scope
        .allows(action)
        .map_err(|error| format!("action {action} is not owned by {extension_id}: {error}"))?;
    let effect = methods
        .iter()
        .find(|method| method.name == action)
        .map(|method| method.effect)
        .ok_or_else(|| format!("action {action} is not declared by {extension_id}"))?;
    if effect == MethodEffect::Destructive && !confirmed {
        return Ok(ActionOutcome::NeedsConfirmation(NeedsConfirmation {
            action: action.to_owned(),
        }));
    }
    let item = event.item.as_ref().map(|item| item.as_str());
    let params = ui::action_params(action, event.node.as_str(), item, value);
    transport.call(action, params).map(ActionOutcome::Called)
}

#[cfg(test)]
mod tests;
