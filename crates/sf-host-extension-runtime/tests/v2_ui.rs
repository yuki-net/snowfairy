//! ダミー拡張の `sf.ui.describe` が、Host の配る前の検証を通ることを確かめる。

use serde_json::{Value, json};
use sf_extension_api::v2::{RpcError, ui::DESCRIBE_METHOD};
use sf_host_extension_runtime::v2::{ExtensionLaunch, HostMethodHandler, JsonRpcExtension};

/// 宣言の取得は Host を呼ばない。
struct NoHost;

impl HostMethodHandler for NoHost {
    fn call(
        &self,
        _extension: &str,
        method: &str,
        _params: Option<&Value>,
    ) -> Result<Value, RpcError> {
        Err(RpcError::new(
            -32601,
            format!("no such host method: {method}"),
        ))
    }
}

fn echo_extension() -> ExtensionLaunch {
    ExtensionLaunch::new("dev.example.echo", env!("CARGO_BIN_EXE_v2-echo-extension"))
}

/// `sf.ui.describe` は設定フォーム・一覧・アクションの宣言を返す。
#[test]
fn ui_describe_declares_a_panel_with_a_form_a_list_and_actions() {
    let host = NoHost;
    let mut extension =
        JsonRpcExtension::spawn(&echo_extension(), &host).expect("extension starts");
    let panels = extension
        .call(&host, DESCRIBE_METHOD, Some(json!({})))
        .expect("describe answers");
    let panels = panels["panels"].as_array().unwrap();
    assert_eq!(panels.len(), 1);
    assert_eq!(panels[0]["panel"]["schema"], json!(1));
    assert!(panels[0]["state"].is_object());
    let text = serde_json::to_string(&panels[0]["panel"]).unwrap();
    // 自名前空間のアクションだけを宣言する。
    assert!(text.contains("dev.example.echo.ui.run"));
    assert!(text.contains("dev.example.echo.ui.wipe"));
    assert!(!text.contains("sf."));
    // Host が配る前に通す検証をここでも通ること。
    let panel: sf_protocol::extension_ui::PanelUi =
        serde_json::from_value(panels[0]["panel"].clone()).unwrap();
    panel.validate("dev.example.echo").unwrap();
    let state: sf_protocol::extension_ui::UiState =
        serde_json::from_value(panels[0]["state"].clone()).unwrap();
    assert!(
        state
            .get("jobs")
            .and_then(sf_protocol::extension_ui::UiValue::items)
            .is_some()
    );
    extension.shutdown(&host);
}
