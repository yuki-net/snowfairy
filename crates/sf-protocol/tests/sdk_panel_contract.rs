//! 本体の `PanelUi` と SDK（拡張が使う型）が同じ JSON 形であることを確かめる。
//!
//! 拡張は SDK の型でパネルを組み、本体はこの crate の型で読む。片方だけに項目が増えると
//! 無言で落ちるため、両方向の往復で JSON が変わらないことを検査する。

use serde_json::{Value, json};
use sf_ext_sdk::ui::PanelUi as SdkPanelUi;
use sf_protocol::extension_ui::PanelUi;

fn literal(text: &str) -> Value {
    json!({ "source": "literal", "value": { "type": "text", "value": text } })
}

/// 全ノード種別を 1 回ずつ含むパネル。
fn every_node_kind() -> Value {
    json!({
        "schema": 1,
        "root": { "id": "dev.example.root", "kind": "column", "gap": 4.0, "children": [
            { "id": "dev.example.row", "kind": "row", "children": [
                { "id": "dev.example.text", "kind": "text", "value": literal("t") },
                { "id": "dev.example.button", "kind": "button", "label": literal("b"),
                  "action": "dev.example.run" }
            ] },
            { "id": "dev.example.split", "kind": "split", "direction": "horizontal", "children": [
                { "id": "dev.example.a", "kind": "separator" },
                { "id": "dev.example.b", "kind": "separator" }
            ] },
            { "id": "dev.example.scroll", "kind": "scroll", "child":
                { "id": "dev.example.form", "kind": "form", "children": [
                    { "id": "dev.example.input", "kind": "input",
                      "value": literal(""), "action": "dev.example.submit" }
                ] } }
        ] }
    })
}

#[test]
fn a_panel_keeps_the_same_json_through_the_host_and_the_sdk_types() {
    let wire = every_node_kind();
    let host: PanelUi = serde_json::from_value(wire.clone()).expect("the host reads it");
    let sdk: SdkPanelUi = serde_json::from_value(wire).expect("the SDK reads it");

    let from_host = serde_json::to_value(&host).expect("serialize host");
    let from_sdk = serde_json::to_value(&sdk).expect("serialize SDK");
    assert_eq!(from_host, from_sdk);

    assert_eq!(host.validate("dev.example"), Ok(()));
    assert_eq!(sdk.validate("dev.example"), Ok(()));
}

#[test]
fn environment_effects_match_the_sdk() {
    let result = json!({ "effects": [
        { "open_environment": "a" }, "close_environment", { "discard_environment": "b" }, "unknown"
    ] });
    let host = sf_protocol::extension_ui::parse_effects(&result);
    let sdk = sf_ext_sdk::ui::parse_effects(&result);
    assert_eq!(host.len(), 3);
    assert_eq!(
        serde_json::to_value(&host).expect("serialize host"),
        serde_json::to_value(&sdk).expect("serialize SDK")
    );
    assert_eq!(
        sf_protocol::extension_ui::ENVIRONMENT_RESOLVE_METHOD,
        sf_ext_sdk::ui::ENVIRONMENT_RESOLVE_METHOD
    );
    assert_eq!(
        sf_protocol::extension_ui::ENVIRONMENT_DISCARD_METHOD,
        sf_ext_sdk::ui::ENVIRONMENT_DISCARD_METHOD
    );
}
