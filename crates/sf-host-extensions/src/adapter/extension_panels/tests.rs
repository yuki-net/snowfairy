//! `extension_panels` の単体テスト。
//!
//! 実プロセスの起動は `sf-extension-worker` の `tests/v2.rs` が担う。ここでは
//! 「宣言の検証」と「効果に応じた確認」の規則だけを見るため、拡張の応答を固定する。

use std::time::Duration;

use serde_json::{Value, json};
use sf_extension_api::v2::{
    RpcNotification,
    method::{MethodEffect, MethodSpec},
    ui::DESCRIBE_METHOD,
};
use sf_protocol::extension_ui::{
    PanelUi, UiAction, UiActionEvent, UiBinding, UiBox, UiButton, UiForm, UiInput, UiItem,
    UiItemKey, UiList, UiNode, UiNodeId, UiNodeKind, UiValue,
};

use super::*;
use crate::adapter::extension_targets::TargetTransport;

/// `sf.ui.describe` と独自アクションに応答する。
struct PanelTransport {
    entries: Vec<Value>,
    calls: Vec<(String, Value)>,
}

impl PanelTransport {
    fn new(entries: Vec<Value>) -> Self {
        Self {
            entries,
            calls: Vec::new(),
        }
    }
}

impl TargetTransport for PanelTransport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.calls.push((method.to_owned(), params));
        if method == DESCRIBE_METHOD {
            return Ok(json!({ "panels": self.entries }));
        }
        Ok(json!({ "ok": true }))
    }

    fn drain(&mut self, _timeout: Duration) -> Result<Vec<RpcNotification>, String> {
        Ok(Vec::new())
    }

    fn is_closed(&mut self) -> bool {
        false
    }
}

fn methods() -> Vec<MethodSpec> {
    vec![
        MethodSpec::new(
            "dev.example.ui.run",
            MethodEffect::Write,
            json!({ "type": "object" }),
            json!({ "type": "object" }),
            "run",
        ),
        MethodSpec::new(
            "dev.example.ui.wipe",
            MethodEffect::Destructive,
            json!({ "type": "object" }),
            json!({ "type": "object" }),
            "wipe",
        ),
    ]
}

/// 設定フォーム・一覧・アクションを持つ宣言パネル。
fn sample_panel() -> Value {
    let input = UiNode::new(
        UiNodeId::new("dev.example.ui.name"),
        UiNodeKind::Input(UiInput {
            value: UiBinding::state("name"),
            placeholder: None,
            action: None,
        }),
    );
    let form = UiNode::new(
        UiNodeId::new("dev.example.ui.form"),
        UiNodeKind::Form(UiForm {
            gap: 0.0,
            children: vec![input],
        }),
    );
    let row = UiNode::new(
        UiNodeId::new("dev.example.ui.row"),
        UiNodeKind::Button(UiButton {
            label: UiBinding::item("title"),
            action: UiAction::new("dev.example.ui.run"),
            primary: false,
            item: None,
            confirm: None,
            prompt: None,
        }),
    );
    let list = UiNode::new(
        UiNodeId::new("dev.example.ui.jobs"),
        UiNodeKind::List(UiList {
            items: UiBinding::state("jobs"),
            item: Box::new(row),
            gap: 0.0,
        }),
    );
    let button = UiNode::new(
        UiNodeId::new("dev.example.ui.run"),
        UiNodeKind::Button(UiButton {
            label: UiBinding::text("Run"),
            action: UiAction::new("dev.example.ui.run"),
            primary: false,
            item: None,
            confirm: None,
            prompt: None,
        }),
    );
    let root = UiNode::new(
        UiNodeId::new("dev.example.ui.root"),
        UiNodeKind::Column(UiBox {
            children: vec![form, list, button],
            ..Default::default()
        }),
    );
    serde_json::to_value(PanelUi::new(root)).unwrap()
}

fn event(action: &str) -> UiActionEvent {
    UiActionEvent {
        node: UiNodeId::new("dev.example.ui.run"),
        action: UiAction::new(action),
        item: None,
        value: None,
    }
}

/// 宣言 1 件。`state` は描画器が `UiBinding` の解決に使う。
fn sample_entry() -> Value {
    json!({
        "panel": sample_panel(),
        "state": {
            "values": {
                "name": { "type": "text", "value": "" },
                "jobs": {
                    "type": "items",
                    "value": [
                        { "key": "job-1", "values": { "title": { "type": "text", "value": "nightly backup" } } }
                    ]
                }
            }
        }
    })
}

#[test]
fn declared_panels_validate_to_the_owner_namespace() {
    let mut transport = PanelTransport::new(vec![sample_entry()]);
    let panels = fetch_panels(&mut transport, "dev.example.ui", None).unwrap();
    assert_eq!(panels.len(), 1);
    let state = &panels[0].state;
    assert!(state.get("jobs").and_then(UiValue::items).is_some());
}

#[test]
fn panels_outside_the_owner_namespace_are_rejected() {
    // 他拡張の名前空間で作られた宣言は配らない。
    let panel: PanelUi = serde_json::from_value(sample_panel()).unwrap();
    let mut root = panel.root;
    root.id = UiNodeId::new("dev.example.other.root");
    let mut transport = PanelTransport::new(vec![json!({
        "panel": serde_json::to_value(PanelUi::new(root)).unwrap(),
        "state": {},
    })]);
    let error = fetch_panels(&mut transport, "dev.example.ui", None).unwrap_err();
    assert!(error.contains("dev.example.ui"), "{error}");
    let _ = panel;
}

#[test]
fn non_panel_results_are_rejected() {
    let mut transport = PanelTransport::new(vec![json!("dev.example.ui.root")]);
    assert!(fetch_panels(&mut transport, "dev.example.ui", None).is_err());
    let mut transport = PanelTransport::new(vec![json!({ "panel": sample_panel(), "state": 42 })]);
    assert!(fetch_panels(&mut transport, "dev.example.ui", None).is_err());
}

#[test]
fn write_actions_are_sent_with_the_event() {
    let mut transport = PanelTransport::new(Vec::new());
    let outcome = invoke_action(
        &mut transport,
        &methods(),
        "dev.example.ui",
        &event("dev.example.ui.run"),
        None,
        None,
        false,
    )
    .unwrap();
    assert!(matches!(outcome, ActionOutcome::Called(_)));
    assert_eq!(transport.calls.len(), 1);
    assert_eq!(transport.calls[0].0, "dev.example.ui.run");
    assert_eq!(transport.calls[0].1["action"], json!("dev.example.ui.run"));
}

#[test]
fn destructive_actions_need_confirmation_before_sending() {
    let mut transport = PanelTransport::new(Vec::new());
    let outcome = invoke_action(
        &mut transport,
        &methods(),
        "dev.example.ui",
        &event("dev.example.ui.wipe"),
        None,
        None,
        false,
    )
    .unwrap();
    assert_eq!(
        outcome,
        ActionOutcome::NeedsConfirmation(NeedsConfirmation {
            action: "dev.example.ui.wipe".to_owned(),
        })
    );
    assert!(transport.calls.is_empty(), "確認前には送らない");

    let outcome = invoke_action(
        &mut transport,
        &methods(),
        "dev.example.ui",
        &event("dev.example.ui.wipe"),
        None,
        None,
        true,
    )
    .unwrap();
    assert!(matches!(outcome, ActionOutcome::Called(_)));
    assert_eq!(transport.calls.len(), 1);
}

#[test]
fn undeclared_or_host_namespaced_actions_are_rejected() {
    let mut transport = PanelTransport::new(Vec::new());
    assert!(
        invoke_action(
            &mut transport,
            &methods(),
            "dev.example.ui",
            &event("dev.example.ui.unknown"),
            None,
            None,
            true,
        )
        .is_err()
    );
    assert!(
        invoke_action(
            &mut transport,
            &methods(),
            "dev.example.ui",
            &event("sf.target.list"),
            None,
            None,
            true,
        )
        .is_err()
    );
    assert!(transport.calls.is_empty());
}

#[test]
fn list_items_round_trip_through_panel_state() {
    // 一覧の行は UiState と同じ UiItem / UiValue で運ぶ。
    let item = UiItem::new(UiItemKey::new("row-1")).with("title", UiValue::Text("job".to_owned()));
    assert_eq!(item.get("title").and_then(UiValue::text), Some("job"));
    let event = UiActionEvent {
        node: UiNodeId::new("dev.example.ui.row"),
        action: UiAction::new("dev.example.ui.run"),
        item: Some(UiItemKey::new("row-1")),
        value: None,
    };
    let mut transport = PanelTransport::new(Vec::new());
    invoke_action(
        &mut transport,
        &methods(),
        "dev.example.ui",
        &event,
        None,
        None,
        false,
    )
    .unwrap();
    assert_eq!(transport.calls[0].1["item"], json!("row-1"));
}

#[test]
fn workspace_root_reaches_describe_and_actions() {
    let mut transport = PanelTransport::new(vec![sample_entry()]);
    fetch_panels(&mut transport, "dev.example.ui", Some("/work/a")).unwrap();
    invoke_action(
        &mut transport,
        &methods(),
        "dev.example.ui",
        &event("dev.example.ui.run"),
        None,
        Some("/work/a"),
        false,
    )
    .unwrap();
    assert_eq!(transport.calls[0].1["workspaceRoot"], json!("/work/a"));
    assert_eq!(transport.calls[1].1["workspaceRoot"], json!("/work/a"));
}
