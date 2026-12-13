//! v2 宣言 UI の QUIC モデル整合を `HostRemoteHandler` 越しに検証する。
//!
//! `targets_wire.rs` と同じく handler を直接駆動する。RequestEnvelope → SessionGrant の
//! 認可 → 台帳振り分け → ResponseEnvelope の経路は、QUIC / WebTransport 越しの実接続と
//! 同じ `HostRemoteHandler::handle` を通る。拡張側はテスト内のモック接続で固定し、
//! 独自メソッド宣言は `V2Methods` へ直接記録する（実 spawn はランタイムの tests/v2.rs が担う）。

mod common;

use std::time::Duration;

use common::{Scope, env, forbidden, grant, handle, runtime};
use serde_json::{Value, json};
use sf_extension_api::v2::{MethodEffect, MethodScope, MethodSpec, RpcNotification, target, ui};
use sf_host::TargetTransport;
use sf_protocol::wire::*;

const EXTENSION: &str = "dev.example.sandbox";
const RUN_METHOD: &str = "dev.example.sandbox.run";
const WIPE_METHOD: &str = "dev.example.sandbox.wipe";

/// `sf.target.list` と `sf.ui.describe`、独自アクションに応答するモック拡張。
struct MockPanelTarget;

fn panel_json() -> Value {
    json!({
        "panels": [{
            "panel": {
                "schema": 1,
                "root": {
                "id": format!("{EXTENSION}.root"),
                "kind": "column",
                "children": [
                    {
                        "id": format!("{EXTENSION}.form"),
                        "kind": "form",
                        "children": [{
                            "id": format!("{EXTENSION}.name"),
                            "kind": "input",
                            "value": { "source": "state", "key": "name" }
                        }]
                    },
                    {
                        "id": format!("{EXTENSION}.jobs"),
                        "kind": "list",
                        "items": { "source": "state", "key": "jobs" },
                        "item": {
                            "id": format!("{EXTENSION}.row"),
                            "kind": "button",
                            "label": { "source": "item", "key": "title" },
                            "action": RUN_METHOD
                        }
                    },
                    {
                        "id": format!("{EXTENSION}.run"),
                        "kind": "button",
                        "label": { "source": "literal", "value": { "type": "text", "value": "Run" } },
                        "action": RUN_METHOD
                    },
                    {
                        "id": format!("{EXTENSION}.wipe"),
                        "kind": "button",
                        "label": { "source": "literal", "value": { "type": "text", "value": "Wipe" } },
                        "action": WIPE_METHOD
                    }
                ]
                }
            },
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
        }]
    })
}

impl TargetTransport for MockPanelTarget {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match method {
            target::LIST_METHOD => Ok(json!({
                "targets": [{
                    "targetId": "sandbox-1",
                    "label": "sandbox",
                    "kind": "sandbox",
                    "status": "ready"
                }]
            })),
            ui::DESCRIBE_METHOD => {
                // Workspace の root は Host が接続から解決する。初期値の欄に写して確かめる。
                let mut result = panel_json();
                if let Some(root) = params.get("workspaceRoot") {
                    result["panels"][0]["state"]["values"]["name"]["value"] = root.clone();
                }
                Ok(result)
            }
            RUN_METHOD | WIPE_METHOD => Ok(json!({ "ok": true, "params": params })),
            ui::ENVIRONMENT_RESOLVE_METHOD | ui::ENVIRONMENT_DISCARD_METHOD => {
                Ok(json!({ "path": "/repo/tree", "params": params }))
            }
            other => Err(format!("mock has no method {other}")),
        }
    }

    fn drain(&mut self, _timeout: Duration) -> Result<Vec<RpcNotification>, String> {
        Ok(Vec::new())
    }

    fn is_closed(&mut self) -> bool {
        false
    }
}

fn attach(env: &common::Env) {
    env.host()
        .targets()
        .lock()
        .unwrap()
        .attach(EXTENSION, Box::new(MockPanelTarget))
        .unwrap();
    let scope = MethodScope::extension(EXTENSION).unwrap();
    let mut catalog = sf_extension_api::v2::MethodCatalog::new();
    for (name, effect) in [
        (RUN_METHOD, MethodEffect::Write),
        (WIPE_METHOD, MethodEffect::Destructive),
    ] {
        catalog
            .insert(
                &scope,
                MethodSpec::new(
                    name,
                    effect,
                    json!({ "type": "object" }),
                    json!({ "type": "object" }),
                    "test",
                ),
            )
            .unwrap();
    }
    env.host().v2_methods().record(EXTENSION, catalog);
}

fn action(extension_id: &str, action: &str, confirmed: bool) -> RequestBody {
    RequestBody::HostV2PanelsAction(HostV2PanelsActionRequest {
        extension_id: extension_id.to_owned(),
        action: action.to_owned(),
        node: format!("{EXTENSION}.run"),
        item: None,
        value: None,
        confirmed,
    })
}

/// 一覧は接続中の拡張の宣言を集め、提供元の名前空間で検証済みのものだけ載る。
#[test]
fn panels_list_collects_validated_panels() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let (_credential, grant) = grant(
        &env,
        Scope::Owner,
        "owner",
        &sf_host::supported_capabilities(),
    );

    let ResponseBody::HostV2PanelsList(response) = handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::HostV2PanelsList(HostV2PanelsListRequest {}),
    ) else {
        panic!("panels list failed");
    };
    assert_eq!(response.panels.len(), 1);
    assert_eq!(response.panels[0].extension_id, EXTENSION);
    assert_eq!(response.panels[0].panel.schema, 1);
    let jobs = response.panels[0]
        .state
        .get("jobs")
        .and_then(sf_protocol::extension_ui::UiValue::items);
    assert_eq!(jobs.map(|items| items.len()), Some(1));
    let root = response.panels[0]
        .state
        .get("name")
        .and_then(sf_protocol::extension_ui::UiValue::text);
    assert!(root.is_some_and(|root| !root.is_empty()), "{root:?}");
}

/// 書き込み操作はそのまま送り、破壊的操作は確認を挟む。
#[test]
fn panel_actions_confirm_destructive_operations() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let (_credential, grant) = grant(
        &env,
        Scope::Owner,
        "owner",
        &sf_host::supported_capabilities(),
    );

    let ResponseBody::HostV2PanelsAction(run) =
        handle(&rt, &env, &grant, 1, action(EXTENSION, RUN_METHOD, false))
    else {
        panic!("run failed");
    };
    assert!(!run.needs_confirmation);
    assert_eq!(run.result.as_ref().unwrap()["ok"], json!(true));

    let ResponseBody::HostV2PanelsAction(wipe) =
        handle(&rt, &env, &grant, 2, action(EXTENSION, WIPE_METHOD, false))
    else {
        panic!("wipe failed");
    };
    assert!(wipe.needs_confirmation);
    assert!(wipe.result.is_none());

    let ResponseBody::HostV2PanelsAction(confirmed) =
        handle(&rt, &env, &grant, 3, action(EXTENSION, WIPE_METHOD, true))
    else {
        panic!("confirmed wipe failed");
    };
    assert!(!confirmed.needs_confirmation);
    assert_eq!(confirmed.result.as_ref().unwrap()["ok"], json!(true));

    // 宣言に無い操作と名前空間の外は拒否する。
    for (number, body) in [
        (4, action(EXTENSION, "dev.example.sandbox.unknown", true)),
        (5, action(EXTENSION, "sf.target.list", true)),
    ] {
        assert!(
            matches!(
                handle(&rt, &env, &grant, number, body),
                ResponseBody::Error(_)
            ),
            "request {number} must be rejected"
        );
    }
}

/// 読み取り専用の Session は一覧だけ使える。
#[test]
fn panels_require_read_for_list_and_execute_for_actions() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let requested =
        CapabilitySet::try_new([CapabilityId::try_new(capability::EXTENSIONS_READ).unwrap()])
            .unwrap();
    let (_credential, grant) = grant(&env, Scope::Workspace, "reader", &requested);

    let ResponseBody::HostV2PanelsList(response) = handle(
        &rt,
        &env,
        &grant,
        1,
        RequestBody::HostV2PanelsList(HostV2PanelsListRequest {}),
    ) else {
        panic!("panels list failed");
    };
    assert_eq!(response.panels.len(), 1);
    // ファイルの読み取り権限が無い接続には Workspace の root を渡さない。
    let root = response.panels[0]
        .state
        .get("name")
        .and_then(sf_protocol::extension_ui::UiValue::text);
    assert_eq!(root, Some(""));

    assert!(forbidden(handle(
        &rt,
        &env,
        &grant,
        2,
        action(EXTENSION, RUN_METHOD, false)
    )));
}

/// 作業環境の依頼は Host が root を付け、解決は絶対 path を返すため `host.manage` を要する。
#[test]
fn environment_requests_carry_the_workspace_root_and_resolve_needs_host_manage() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let request = |method: &str| {
        RequestBody::HostV2PanelsAction(HostV2PanelsActionRequest {
            extension_id: EXTENSION.to_owned(),
            action: method.to_owned(),
            node: method.to_owned(),
            item: Some("tree-1".to_owned()),
            value: None,
            confirmed: true,
        })
    };
    let (_credential, owner) = grant(&env, Scope::Owner, "owner", &common::owner_capabilities());
    let ResponseBody::HostV2PanelsAction(resolved) = handle(
        &rt,
        &env,
        &owner,
        1,
        request(ui::ENVIRONMENT_RESOLVE_METHOD),
    ) else {
        panic!("resolve failed");
    };
    let result = resolved.result.unwrap();
    assert_eq!(result["params"]["id"], json!("tree-1"));
    assert!(result["params"]["workspaceRoot"].is_string(), "{result}");

    let requested = CapabilitySet::try_new(
        [capability::FILES_READ, capability::FILES_WRITE]
            .map(|name| CapabilityId::try_new(name).unwrap()),
    )
    .unwrap();
    let (_credential, writer) = grant(&env, Scope::Workspace, "writer", &requested);
    assert!(forbidden(handle(
        &rt,
        &env,
        &writer,
        2,
        request(ui::ENVIRONMENT_RESOLVE_METHOD)
    )));
}

/// 拡張を実行できても Workspace へ書き込めない Session には操作を渡さない。
///
/// `workspaceRoot` を渡さないことは認可の代わりにならない。拡張は以前に受け取った
/// root を保持できるため、権限そのものを要求する。
#[test]
fn panels_require_write_for_actions() {
    let env = env();
    let rt = runtime();
    attach(&env);
    let requested = CapabilitySet::try_new(
        [capability::EXTENSIONS_EXECUTE, capability::EXTENSIONS_READ]
            .map(|name| CapabilityId::try_new(name).unwrap()),
    )
    .unwrap();
    let (_credential, executor) = grant(&env, Scope::Workspace, "executor", &requested);

    assert!(forbidden(handle(
        &rt,
        &env,
        &executor,
        1,
        action(EXTENSION, RUN_METHOD, false)
    )));
}
