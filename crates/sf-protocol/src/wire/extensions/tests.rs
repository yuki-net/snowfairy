use super::*;
use crate::wire::{RequestBody, ResponseBody};

#[test]
fn older_clients_can_ignore_the_independent_view_contract() {
    #[derive(serde::Deserialize)]
    struct LegacyContribution {
        extension_id: String,
        declaration: crate::extension_ui::StaticContributions,
    }
    let wire = serde_json::json!({
        "extension_id":"snowfairy.terminal",
        "declaration":{"schema":1},
        "views":{"schema":1,"views":[]}
    });
    let old: LegacyContribution = serde_json::from_value(wire).unwrap();
    assert_eq!(old.extension_id, "snowfairy.terminal");
    assert_eq!(old.declaration.schema, 1);
}

#[test]
fn the_list_is_a_host_level_read_without_a_workspace() {
    let request = RequestBody::HostExtensions(HostExtensionsListRequest {});
    assert_eq!(request.method(), "host.extensions.list");
    assert_eq!(request.workspace_id(), None);
}

#[test]
fn changing_enabled_state_requires_extension_management() {
    let request = RequestBody::HostExtensionSetEnabled(HostExtensionSetEnabledRequest {
        id: "dev.example.terminal".to_owned(),
        enabled: false,
    });
    assert_eq!(request.method(), "host.extensions.set_enabled");
    assert_eq!(
        request.required_capability(),
        Some(crate::wire::capability::EXTENSIONS_MANAGE)
    );
    assert_eq!(request.workspace_id(), None);
    let encoded = serde_json::to_value(&request).unwrap();
    assert_eq!(
        serde_json::from_value::<RequestBody>(encoded).unwrap(),
        request
    );
}

#[test]
fn capability_inspection_and_changes_have_separate_permissions() {
    let read = RequestBody::HostExtensionCapabilities(HostExtensionCapabilitiesRequest {
        id: "dev.example".into(),
    });
    let write = RequestBody::HostExtensionSetCapability(HostExtensionSetCapabilityRequest {
        id: "dev.example".into(),
        manifest_digest: "a".repeat(64),
        capability: "process.pty".into(),
        version: "1.0.0".into(),
        approved: true,
    });
    assert_eq!(
        read.required_capability(),
        Some(crate::wire::capability::EXTENSIONS_READ)
    );
    assert_eq!(
        write.required_capability(),
        Some(crate::wire::capability::EXTENSIONS_MANAGE)
    );
    assert_eq!(read.workspace_id(), None);
    assert_eq!(write.workspace_id(), None);
    assert_eq!(
        serde_json::from_str::<RequestBody>(&serde_json::to_string(&write).unwrap()).unwrap(),
        write
    );
}

#[test]
fn extension_dispatch_requires_explicit_host_wide_capability() {
    let request = RequestBody::HostExtensionDispatch(HostExtensionDispatchRequest {
        id: "dev.example".into(),
        operation: "inspect".into(),
        payload: "{}".into(),
    });
    assert_eq!(
        request.required_capability(),
        Some(crate::wire::capability::EXTENSIONS_EXECUTE)
    );
    assert_eq!(request.workspace_id(), None);
    assert_eq!(
        serde_json::from_value::<RequestBody>(serde_json::to_value(&request).unwrap()).unwrap(),
        request
    );
    assert!(
        serde_json::from_value::<HostExtensionDispatchRequest>(serde_json::json!({
            "id":"dev.example", "operation":"inspect", "payload":"{}", "session":"forged"
        }))
        .is_err()
    );
}

#[test]
fn extension_event_publish_requires_execute_capability_and_its_workspace() {
    let workspace_id = crate::wire::WorkspaceId::try_new("workspace-1").unwrap();
    let request = RequestBody::HostExtensionEvent(HostExtensionEventRequest {
        workspace_id: workspace_id.clone(),
        extension_id: "dev.example.git".into(),
        topic: "status.changed".into(),
        payload: ExtensionEventPayload::try_new(serde_json::json!({"branch": "main"})).unwrap(),
    });
    assert_eq!(request.method(), "host.extensions.event");
    assert_eq!(
        request.required_capability(),
        Some(crate::wire::capability::EXTENSIONS_EXECUTE)
    );
    assert_eq!(request.workspace_id(), Some(&workspace_id));

    let encoded = serde_json::to_value(&request).unwrap();
    assert_eq!(encoded["type"], "host.extensions.event");
    assert_eq!(
        serde_json::from_value::<RequestBody>(encoded).unwrap(),
        request
    );
    assert!(
        serde_json::from_value::<HostExtensionEventRequest>(serde_json::json!({
            "workspace_id": "workspace-1",
            "extension_id": "dev.example.git",
            "topic": "status.changed",
            "payload": {},
            "session": "forged",
        }))
        .is_err(),
        "不明な field は拒否する"
    );

    let response = ResponseBody::HostExtensionEvent(HostExtensionEventResponse {
        workspace_id,
        extension_id: "dev.example.git".into(),
        topic: "status.changed".into(),
        event_sequence: crate::wire::EventSequence::new(7),
    });
    assert_eq!(response.method(), Some("host.extensions.event"));
    let encoded = serde_json::to_value(&response).unwrap();
    assert_eq!(
        serde_json::from_value::<ResponseBody>(encoded).unwrap(),
        response
    );
}

#[test]
fn extension_event_request_rejects_oversized_payload_on_the_wire() {
    let workspace_id = crate::wire::WorkspaceId::try_new("workspace-1").unwrap();
    let oversized = serde_json::json!({"blob": "x".repeat(MAX_EXTENSION_EVENT_PAYLOAD_BYTES)});
    let wire = serde_json::json!({
        "type": "host.extensions.event",
        "payload": {
            "workspace_id": "workspace-1",
            "extension_id": "dev.example.git",
            "topic": "status.changed",
            "payload": oversized,
        }
    });
    assert!(serde_json::from_value::<RequestBody>(wire).is_err());
    assert!(ExtensionEventPayload::try_new(oversized).is_err());
    let _ = workspace_id;
}

#[test]
fn declarations_round_trip_through_the_common_envelopes() {
    let response = HostExtensionsListResponse {
        extensions: vec![HostExtension {
            id: "dev.example.terminal".to_owned(),
            version: "0.2.0".to_owned(),
            installed: true,
            enabled: false,
            active: None,
            incompatible: false,
            bundled: true,
        }],
        contributions: vec![HostExtensionContributions {
            extension_id: "dev.example.terminal".to_owned(),
            views: None,
            chrome: None,
            declaration: crate::extension_ui::StaticContributions {
                schema: 1,
                default_locale: "en-US".to_owned(),
                settings: Vec::new(),
                themes: Vec::new(),
                translations: vec![crate::extension_ui::ContributedTranslation {
                    target: "dev.example.terminal".to_owned(),
                    locale: "ja-JP".to_owned(),
                    messages: [("title".to_owned(), "端末".to_owned())]
                        .into_iter()
                        .collect(),
                }],
            },
        }],
    };
    let body = ResponseBody::HostExtensions(response.clone());
    assert_eq!(body.method(), Some("host.extensions.list"));
    let encoded = serde_json::to_value(&body).unwrap();
    assert_eq!(encoded["type"], "host.extensions.list");
    assert_eq!(
        serde_json::from_value::<ResponseBody>(encoded).unwrap(),
        body
    );
}

#[test]
fn a_declaration_without_the_incompatible_field_is_read_as_compatible() {
    // この field を書かない旧い Host の宣言も読める。
    let declaration: HostExtension = serde_json::from_str(
        r#"{"id":"dev.example.one","version":"0.1.0","installed":true,"enabled":true}"#,
    )
    .unwrap();
    assert!(!declaration.incompatible);
    assert!(!declaration.bundled);
    let old_response: HostExtensionsListResponse =
        serde_json::from_str(r#"{"extensions":[]}"#).unwrap();
    assert!(old_response.contributions.is_empty());
}
