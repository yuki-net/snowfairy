//! 拡張操作の capability ゲートと拡張カタログを QUIC 無しで検証する。
//!
//! 拡張カタログ・署名の検証は Host の責務のため Host 側に残す。

mod common;

#[path = "remote_extensions_events/mod.rs"]
mod events;

use common::{Scope, env, forbidden, grant, handle, owner_capabilities, runtime};
use sf_host::BackendHost;
use sf_protocol::wire::*;

fn extension_capabilities(extra: &[&str]) -> CapabilitySet {
    let mut capabilities = vec![CapabilityId::try_new(capability::WORKSPACES_CONNECT).unwrap()];
    capabilities.extend(
        extra
            .iter()
            .map(|value| CapabilityId::try_new(*value).unwrap()),
    );
    CapabilitySet::try_new(capabilities).unwrap()
}

fn dispatch_request() -> HostExtensionDispatchRequest {
    HostExtensionDispatchRequest {
        id: "dev.example.missing".into(),
        operation: "inspect".into(),
        payload: "{}".into(),
    }
}

fn capability_request() -> HostExtensionSetCapabilityRequest {
    HostExtensionSetCapabilityRequest {
        id: "dev.example.one".into(),
        manifest_digest: "a".repeat(64),
        capability: "process.pty".into(),
        version: "1.0.0".into(),
        approved: false,
    }
}

/// 拡張の各操作は対応する capability を要求する。目録の読み取りは extensions.read。

#[test]
fn extension_requests_require_the_matching_capability() {
    let env = env();
    let rt = runtime();

    // 目録が空の間は既定の応答が返る。
    let (_reader_credential, reader) = grant(
        &env,
        Scope::Workspace,
        "extension-reader",
        &extension_capabilities(&[capability::EXTENSIONS_READ]),
    );
    assert_eq!(
        handle(
            &rt,
            &env,
            &reader,
            1,
            RequestBody::HostExtensions(HostExtensionsListRequest {})
        ),
        ResponseBody::HostExtensions(HostExtensionsListResponse::default())
    );
    assert!(forbidden(handle(
        &rt,
        &env,
        &reader,
        2,
        RequestBody::HostExtensionSetEnabled(HostExtensionSetEnabledRequest {
            id: "dev.example.terminal".into(),
            enabled: false
        })
    )));
    assert!(forbidden(handle(
        &rt,
        &env,
        &reader,
        3,
        RequestBody::HostExtensionSetCapability(capability_request())
    )));
    assert!(forbidden(handle(
        &rt,
        &env,
        &reader,
        4,
        RequestBody::HostExtensionDispatch(dispatch_request())
    )));

    // 宣言を要求しない接続は目録すら読めない。
    let (_unread_credential, unread) = grant(
        &env,
        Scope::Workspace,
        "extension-unread",
        &extension_capabilities(&[]),
    );
    assert!(forbidden(handle(
        &rt,
        &env,
        &unread,
        5,
        RequestBody::HostExtensions(HostExtensionsListRequest {})
    )));

    // 目録へ登録すると、所有者は有効化を反映できる。
    let mut catalog =
        sf_host_extensions_entry::ExtensionCatalog::open(env.state.path().join("extensions"))
            .unwrap();
    catalog
        .register(sf_host_extensions_entry::ExtensionEntry::new(
            sf_host_extensions_entry::ExtensionPackageId::try_new("dev.example.one").unwrap(),
            sf_host_extensions_entry::ExtensionVersion::parse("0.2.0").unwrap(),
            sf_host_extensions_entry::ExtensionState::installed(true),
        ))
        .unwrap();
    drop(catalog);
    let (_owner_credential, owner) =
        grant(&env, Scope::Owner, "extension-owner", &owner_capabilities());
    assert_eq!(
        handle(
            &rt,
            &env,
            &owner,
            6,
            RequestBody::HostExtensionSetEnabled(HostExtensionSetEnabledRequest {
                id: "dev.example.one".to_owned(),
                enabled: false
            })
        ),
        ResponseBody::HostExtensionSetEnabled(HostExtensionSetEnabledResponse {
            id: "dev.example.one".to_owned(),
            enabled: false
        })
    );
    let reopened =
        sf_host_extensions_entry::ExtensionCatalog::open(env.state.path().join("extensions"))
            .unwrap();
    assert!(
        !reopened
            .get(&sf_host_extensions_entry::ExtensionPackageId::try_new("dev.example.one").unwrap())
            .unwrap()
            .state
            .is_enabled()
    );

    // extensions.manage は有効化と能力設定ができるが、dispatch はできない。
    let (_manager_credential, manager) = grant(
        &env,
        Scope::Workspace,
        "extension-manager",
        &extension_capabilities(&[capability::EXTENSIONS_MANAGE]),
    );
    assert!(
        manager
            .capabilities()
            .iter()
            .any(|c| c.as_str() == capability::EXTENSIONS_MANAGE)
    );
    assert!(
        !manager
            .capabilities()
            .iter()
            .any(|c| c.as_str() == capability::HOST_MANAGE)
    );
    assert_eq!(
        handle(
            &rt,
            &env,
            &manager,
            7,
            RequestBody::HostExtensionSetEnabled(HostExtensionSetEnabledRequest {
                id: "dev.example.one".to_owned(),
                enabled: true
            })
        ),
        ResponseBody::HostExtensionSetEnabled(HostExtensionSetEnabledResponse {
            id: "dev.example.one".to_owned(),
            enabled: true
        })
    );
    assert_eq!(
        handle(
            &rt,
            &env,
            &manager,
            8,
            RequestBody::HostExtensionSetCapability(capability_request())
        ),
        ResponseBody::HostExtensionSetCapability(HostExtensionSetCapabilityResponse {
            id: "dev.example.one".into(),
            manifest_digest: "a".repeat(64),
            capability: "process.pty".into(),
            version: "1.0.0".into(),
            approved: false
        })
    );
    assert!(forbidden(handle(
        &rt,
        &env,
        &manager,
        9,
        RequestBody::HostExtensionDispatch(dispatch_request())
    )));

    // dispatch は extensions.execute か host.manage が要る。未宣言の拡張なら FORBIDDEN 以外の
    // error になる。reserved operation は拒否され、session は切れない。
    let result = handle(
        &rt,
        &env,
        &owner,
        10,
        RequestBody::HostExtensionDispatch(dispatch_request()),
    );
    assert!(
        matches!(result, ResponseBody::Error(ref error) if error.code.as_str() != FORBIDDEN),
        "undeclared extension dispatch fails without FORBIDDEN: {result:?}"
    );
    let reserved = handle(
        &rt,
        &env,
        &owner,
        11,
        RequestBody::HostExtensionDispatch(HostExtensionDispatchRequest {
            id: "dev.example.one".into(),
            operation: "snowfairy.system.release-claims".into(),
            payload: "{}".into(),
        }),
    );
    assert!(
        matches!(reserved, ResponseBody::Error(ref error)
            if error.code.as_str() != FORBIDDEN
                && error.detail.as_deref().is_some_and(|detail| detail.contains("reserved extension operation"))),
        "reserved extension operation must be rejected: {reserved:?}"
    );
    assert!(matches!(
        handle(
            &rt,
            &env,
            &owner,
            12,
            RequestBody::WorkspaceList(WorkspaceListRequest::default())
        ),
        ResponseBody::WorkspaceList(_)
    ));
}

/// 実行中の package が無い Host は dispatch を拒否する（fail-closed）。
///
/// 操作ごとの能力と resource は package の `dispatch` 宣言だけが決める。Host は
/// 操作名を持たないため、検証済み manifest を持つ実行中 package が無ければ能力を
/// 判定できず、dispatch を実行せずに失敗させる。拡張が返した診断文言も Client へ
/// 渡さない。宣言を持つ package を導入した状態の能力判定は extensions route の
/// e2e（`git_extension_e2e`）で確認する。
#[test]
fn git_dispatch_without_a_running_package_is_closed() {
    let env = env();
    let rt = runtime();
    let (_executor_credential, executor) = grant(
        &env,
        Scope::Workspace,
        "git-executor",
        &extension_capabilities(&[
            capability::EXTENSIONS_EXECUTE,
            "workspace.git.read",
            "workspace.git.write",
        ]),
    );
    let denied = handle(
        &rt,
        &env,
        &executor,
        1,
        RequestBody::HostExtensionDispatch(HostExtensionDispatchRequest {
            id: "snowfairy.git".into(),
            operation: "git.v1.status".into(),
            payload: "{}".into(),
        }),
    );
    assert!(
        matches!(denied, ResponseBody::Error(ref error)
            if error.detail.as_deref() == Some("拡張の操作に失敗しました")),
        "実行中の package が無ければ拒否し、内部の文言は返さない: {denied:?}"
    );
}
