use super::*;

/// `host.extensions.event`（拡張イベントの発行）は host.manage を要求する。
///
/// extension_id を呼び出し元が自由に選べるため、extensions.execute だけでは他の拡張に
/// なりすませてしまう。認可を通過した要求は runtime の検証へ進み、未登録の拡張なら
/// NOT_FOUND になる (#491)。
#[test]
fn extension_event_publish_requires_host_manage() {
    let env = env();
    let rt = runtime();

    let event_request = || {
        RequestBody::HostExtensionEvent(HostExtensionEventRequest {
            workspace_id: env.workspace.clone(),
            extension_id: "dev.example.one".into(),
            topic: "status.changed".into(),
            payload: ExtensionEventPayload::try_new(serde_json::json!({"branch": "main"})).unwrap(),
        })
    };

    // extensions.read / extensions.manage だけでは発行できない。
    let (_reader_credential, reader) = grant(
        &env,
        Scope::Workspace,
        "event-reader",
        &extension_capabilities(&[capability::EXTENSIONS_READ]),
    );
    assert!(forbidden(handle(&rt, &env, &reader, 1, event_request())));
    let (_manager_credential, manager) = grant(
        &env,
        Scope::Workspace,
        "event-manager",
        &extension_capabilities(&[capability::EXTENSIONS_MANAGE]),
    );
    assert!(forbidden(handle(&rt, &env, &manager, 2, event_request())));

    // extensions.execute でも発行できない。発行元を拡張に束縛できないため、
    // Web のような Session に発行を許すと他の拡張の名前を借りられてしまう。
    let (_executor_credential, executor) = grant(
        &env,
        Scope::Workspace,
        "event-executor",
        &extension_capabilities(&[capability::EXTENSIONS_EXECUTE]),
    );
    assert!(forbidden(handle(&rt, &env, &executor, 3, event_request())));

    // host.manage を持つ Session だけが capability 検証を通過し、runtime の検証結果が返る。
    let (_owner_credential, owner) =
        grant(&env, Scope::Owner, "event-owner", &owner_capabilities());
    assert!(matches!(
        handle(
            &rt,
            &env,
            &owner,
            4,
            RequestBody::WorkspaceConnect(WorkspaceConnectRequest {
                workspace_id: env.workspace.clone(),
            })
        ),
        ResponseBody::WorkspaceConnect(_)
    ));
    let result = handle(&rt, &env, &owner, 5, event_request());
    assert!(
        matches!(result, ResponseBody::Error(ref error) if error.code.as_str() == NOT_FOUND),
        "この環境には発行可能な拡張が無いため未登録扱いで拒否される: {result:?}"
    );
}

/// Web の capability（extensions.execute を含む）だけを持つ Session は、`snowfairy.git` を
/// 名乗って拡張イベントを発行できない。
///
/// workspace.git.read を持つ Session には Git 拡張のイベントが伏せ字なしで届くため、
/// 発行を許すと偽の `git.status_changed` で本物の status を捨てさせられる (#491)。
#[test]
fn web_session_cannot_publish_as_the_git_extension() {
    let env = env();
    let rt = runtime();
    // crates/sf-app-core/src/web_capabilities.rs の Web Session と同じ集合。
    let (_web_credential, web) = grant(
        &env,
        Scope::Workspace,
        "web-session",
        &extension_capabilities(&[
            capability::WORKSPACES,
            capability::WORKSPACES_CONNECT,
            capability::WORKSPACES_SWITCH,
            capability::WORKSPACE_SYNC,
            capability::WORKSPACE_TERMINAL,
            capability::WORKSPACE_GIT_READ,
            capability::WORKBENCH_WRITE,
            capability::DOCUMENTS_READ,
            capability::DOCUMENTS_WRITE,
            capability::FILES_READ,
            capability::FILES_WRITE,
            capability::EXTENSIONS_READ,
            capability::EXTENSIONS_MANAGE,
            capability::EXTENSIONS_EXECUTE,
        ]),
    );
    let publish = |number: u64, payload: serde_json::Value| {
        handle(
            &rt,
            &env,
            &web,
            number,
            RequestBody::HostExtensionEvent(HostExtensionEventRequest {
                workspace_id: env.workspace.clone(),
                extension_id: "snowfairy.git".into(),
                topic: "git.status_changed".into(),
                payload: ExtensionEventPayload::try_new(payload).unwrap(),
            }),
        )
    };
    // revision を巨大値にすれば、Desktop 側の購読が以後の本物の status を捨てる。
    assert!(forbidden(publish(
        1,
        serde_json::json!({"revision": u64::MAX, "status": {"branch": "forged"}})
    )));
}

/// 署名済みの `.snowfairy` package を組み立てる。開発 mode の Host が署名なしも受け付ける。
fn write_package(
    directory: &std::path::Path,
    files: &[(&str, &[u8])],
    manifest: &serde_json::Value,
) -> std::path::PathBuf {
    use std::io::Write as _;
    let path = directory.join("package.snowfairy");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    writer
        .start_file(sf_host_extensions_entry::MANIFEST_NAME, options)
        .unwrap();
    writer
        .write_all(&sf_host_extensions_entry::manifest_text::encode(manifest).unwrap())
        .unwrap();
    for (name, bytes) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
    path
}

/// 開発 mode の署名なし package でも、導入した translations は再起動後にそのまま読める。
#[test]
fn unsigned_development_package_translations_survive_a_restart() {
    use sha2::Digest as _;
    let state = tempfile::tempdir().unwrap();
    let contents = r#"{"schema":1,"translations":[{"target":"dev.example.terminal","locale":"ja-JP","messages":{"title":"端末"}},{"target":"snowfairy.core","locale":"fr-FR","messages":{"command.save-document":"Enregistrer"}}]}"#
        .as_bytes();
    let manifest = serde_json::json!({
        "schema": sf_host_extensions_entry::PACKAGE_SCHEMA, "kind": "extension",
        "id": "dev.example.japanese", "version": "0.1.0", "name": "Japanese",
        "requires": {"extension.contributions": "1.0.0"},
        "files": [{"path":"contributions.json", "sha256":format!("{:x}", sha2::Sha256::digest(contents))}]
    });
    let package = write_package(state.path(), &[("contributions.json", contents)], &manifest);
    let installer =
        BackendHost::start_development_with_state_directory(state.path().to_owned()).unwrap();
    assert!(
        installer
            .install_extension(&package, true)
            .unwrap()
            .is_installed()
    );
    drop(installer);

    let restarted =
        BackendHost::start_development_with_state_directory(state.path().to_owned()).unwrap();
    let contributions = restarted.extensions().unwrap().contributions;
    assert_eq!(contributions.len(), 1);
    assert_eq!(contributions[0].extension_id, "dev.example.japanese");
    assert_eq!(
        contributions[0].declaration.translations[0].target,
        "dev.example.terminal"
    );
    assert_eq!(
        contributions[0].declaration.translations[0].messages["title"],
        "端末"
    );
    assert_eq!(
        contributions[0].declaration.translations[1].target,
        "snowfairy.core"
    );
    assert_eq!(
        contributions[0].declaration.translations[1].messages["command.save-document"],
        "Enregistrer"
    );
}
