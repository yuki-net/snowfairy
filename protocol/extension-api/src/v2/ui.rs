//! `sf.ui.*`。v2 拡張の宣言 UI を既存 `PanelUi` へ接続する。
//!
//! 拡張はパネルの中身だけを JSON で宣言し、描画は Desktop / Web 共通の
//! `PanelUi` 描画器が行う。Host は `sf.ui.describe` で宣言を受け取り、
//! `PanelUi::validate(owner)` で提供元の名前空間に束縛してから配る。
//! ボタン押下などの操作は [`UiActionEvent`] として `<拡張ID>.*` の独自メソッドへ
//! 送り、効果が `destructive` の場合は実行前に確認を挟む。

use std::{error::Error, fmt};

use serde_json::Value;

use crate::v2::method::{MethodEffect, MethodSpec};

/// `sf.ui` Capability の名前。
pub const UI_CAPABILITY: &str = "sf.ui";
/// `sf.ui` Capability の版。
pub const UI_VERSION: &str = "1.0";
/// 宣言パネルの取得。params は空で、result は PanelUi 互換 JSON の配列。
pub const DESCRIBE_METHOD: &str = "sf.ui.describe";

/// `sf.ui.describe` の result。`panels` の各要素は `PanelUi` として読める JSON。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiDescribeResult {
    pub panels: Vec<Value>,
}

/// UI 宣言の読み取り失敗。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiError {
    /// result の形が契約と違う。
    Params,
}

impl fmt::Display for UiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Params => formatter.write_str("ui describe result is invalid"),
        }
    }
}

impl Error for UiError {}

/// `sf.ui.describe` の result を読む。各要素は `PanelUi` 互換の object であることだけを
/// ここで確かめ、名前空間や構造の検証は `PanelUi::validate` に任せる。
pub fn parse_describe_result(result: &Value) -> Result<UiDescribeResult, UiError> {
    let panels = result
        .get("panels")
        .and_then(Value::as_array)
        .ok_or(UiError::Params)?;
    for panel in panels {
        if !panel.is_object() {
            return Err(UiError::Params);
        }
    }
    Ok(UiDescribeResult {
        panels: panels.clone(),
    })
}

/// `sf.ui.*` の OpenRPC 定義。宣言の取得は読み取り操作として載せる。
pub fn ui_methods() -> Vec<MethodSpec> {
    vec![MethodSpec::new(
        DESCRIBE_METHOD,
        MethodEffect::Read,
        serde_json::json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }),
        serde_json::json!({
            "type": "object",
            "properties": {
                "panels": {
                    "type": "array",
                    "items": { "type": "object" }
                }
            },
            "required": ["panels"],
            "additionalProperties": false
        }),
        "宣言パネルの取得。描画は PanelUi 描画器が行う",
    )]
}

/// 操作イベントを拡張の独自メソッドへ送る params。
/// `action` は `PanelUi::validate` を通った `<拡張ID>.*` の名前である。
pub fn action_params(action: &str, node: &str, item: Option<&str>, value: Option<&str>) -> Value {
    let mut params = serde_json::json!({
        "action": action,
        "node": node,
    });
    if let Some(item) = item {
        params["item"] = Value::String(item.to_owned());
    }
    if let Some(value) = value {
        params["value"] = Value::String(value.to_owned());
    }
    params
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_panel() -> Value {
        json!({
            "schema": 1,
            "root": {
                "id": "dev.example.ui.root",
                "kind": {
                    "column": {
                        "children": [
                            {
                                "id": "dev.example.ui.run",
                                "kind": {
                                    "button": {
                                        "label": { "source": "literal", "value": { "type": "text", "value": "Run" } },
                                        "action": "dev.example.ui.run"
                                    }
                                }
                            }
                        ]
                    }
                }
            }
        })
    }

    #[test]
    fn describe_result_keeps_panel_json_for_panel_ui_validation() {
        let result = json!({ "panels": [sample_panel()] });
        let parsed = parse_describe_result(&result).unwrap();
        assert_eq!(parsed.panels.len(), 1);
        assert_eq!(parsed.panels[0]["schema"], json!(1));
    }

    #[test]
    fn describe_result_rejects_non_object_panels() {
        assert_eq!(
            parse_describe_result(&json!({ "panels": ["dev.example.ui.root"] })),
            Err(UiError::Params)
        );
        assert_eq!(parse_describe_result(&json!({})), Err(UiError::Params));
    }

    #[test]
    fn ui_describe_is_a_read_method() {
        let methods = ui_methods();
        assert_eq!(methods.len(), 1);
        assert_eq!(methods[0].name, DESCRIBE_METHOD);
        assert_eq!(methods[0].effect, MethodEffect::Read);
        assert!(!methods[0].effect.requires_confirmation());
        assert_eq!(methods[0].params["additionalProperties"], json!(false));
        assert_eq!(methods[0].result["required"], json!(["panels"]));
    }

    #[test]
    fn action_params_carry_the_event_without_extra_keys() {
        let params = action_params(
            "dev.example.ui.run",
            "dev.example.ui.run",
            Some("row-1"),
            None,
        );
        assert_eq!(
            params,
            json!({
                "action": "dev.example.ui.run",
                "node": "dev.example.ui.run",
                "item": "row-1",
            })
        );
    }
}
