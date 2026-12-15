//! v2 拡張の宣言 UI と既存 `PanelUi` の接続。
//!
//! 拡張はパネルの中身だけを `sf.ui.describe` で JSON 宣言し、描画は Desktop / Web
//! 共通の `PanelUi` 描画器が行う。Host は受け取った宣言を `PanelUi::validate(owner)`
//! で提供元の名前空間に束縛してから配り、名前空間の外れた宣言はここで落とす。
//! ボタン押下などの操作は `<拡張ID>.*` の独自メソッドへ送り、効果が `destructive`
//! の場合は呼び出し前に確認を求める（効果は `sf.lifecycle.init` の宣言から読む）。

use serde_json::Value;
use sf_extension_api::v2::{
    method::{MethodEffect, MethodScope, MethodSpec},
    ui,
};
use sf_protocol::extension_ui::{HostPanel, PanelUi, UiActionEvent, UiState};

use crate::adapter::extension_targets::TargetTransport;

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

/// `sf.ui.describe` の result を `PanelUi` として検証する。
///
/// 戻り値は宣言と初期状態の組。`state` は描画器が `UiBinding` の解決に使う。
/// 1 パネルの失敗はその拡張の記録に残し、他のパネルや拡張は止めない。
/// 呼び出し側は拡張ごとに失敗を集める。
pub fn describe_panels(result: &Value, extension_id: &str) -> Result<Vec<HostPanel>, String> {
    let described = ui::parse_describe_result(result).map_err(|error| error.to_string())?;
    let mut panels = Vec::with_capacity(described.panels.len());
    for entry in &described.panels {
        let panel: PanelUi = serde_json::from_value(entry.panel.clone())
            .map_err(|error| format!("ui panel is not a PanelUi: {error}"))?;
        panel
            .validate(extension_id)
            .map_err(|error| format!("ui panel is not owned by {extension_id}: {error}"))?;
        let state: UiState = serde_json::from_value(entry.state.clone())
            .map_err(|error| format!("ui state is not a UiState: {error}"))?;
        panels.push(HostPanel {
            extension_id: extension_id.to_owned(),
            panel,
            state,
            title: entry.title.clone(),
            header: entry.placement == ui::UiPlacement::Header,
            refresh_after_ms: described.refresh_after_ms,
        });
    }
    Ok(panels)
}

/// `sf.ui.describe` の params。Workspace が無ければ空 object を送る。
pub fn describe_params(workspace_root: Option<&str>) -> Value {
    match workspace_root {
        Some(root) => serde_json::json!({ "workspaceRoot": root }),
        None => serde_json::json!({}),
    }
}

/// `sf.ui.describe` で宣言を受け取り、`PanelUi` として検証する。
pub fn fetch_panels(
    transport: &mut dyn TargetTransport,
    extension_id: &str,
    workspace_root: Option<&str>,
) -> Result<Vec<HostPanel>, String> {
    let result = transport.call(ui::DESCRIBE_METHOD, describe_params(workspace_root))?;
    describe_panels(&result, extension_id)
}

/// アクションの名前空間・宣言・効果を確かめる。`destructive` で未確認なら
/// 確認要求を返し、送ってよい場合だけ `None` を返す。
pub fn check_action(
    methods: &[MethodSpec],
    extension_id: &str,
    action: &str,
    confirmed: bool,
) -> Result<Option<NeedsConfirmation>, String> {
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
        return Ok(Some(NeedsConfirmation {
            action: action.to_owned(),
        }));
    }
    Ok(None)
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
    workspace_root: Option<&str>,
    confirmed: bool,
) -> Result<ActionOutcome, String> {
    let action = event.action.as_str();
    if let Some(needs) = check_action(methods, extension_id, action, confirmed)? {
        return Ok(ActionOutcome::NeedsConfirmation(needs));
    }
    let item = event.item.as_ref().map(|item| item.as_str());
    let params = ui::action_params(action, event.node.as_str(), item, value, workspace_root);
    transport.call(action, params).map(ActionOutcome::Called)
}

#[cfg(test)]
mod tests;
