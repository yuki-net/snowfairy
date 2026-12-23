use sf_host::BackendHost;
use sf_protocol::wire::{FileTreeRequest, RequestBody, ResponseBody};
use sf_protocol::workspace::FileEntryKind;

#[test]
fn desktop_and_wire_directory_creation_share_runtime_scope_and_tree_updates() {
    let root = tempfile::tempdir().unwrap();
    let foreign = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let client = host.connect(root.path()).unwrap();
    let subscription = client.subscribe().unwrap();
    host.workspaces()
        .create_directory(root.path(), "desktop-folder")
        .unwrap();
    assert!(root.path().join("desktop-folder").is_dir());
    assert!(
        subscription
            .recv_timeout(std::time::Duration::from_secs(2))
            .is_ok()
    );
    let path = sf_protocol::wire::WorkspaceRelativePath::parse("wire-folder").unwrap();
    assert!(matches!(
        client
            .request(RequestBody::CreateDirectory(
                sf_protocol::wire::CreateDirectoryRequest {
                    workspace_id: client.workspace_id().clone(),
                    path: path.clone(),
                }
            ))
            .unwrap(),
        ResponseBody::CreateDirectory(_)
    ));
    assert!(root.path().join("wire-folder").is_dir());
    assert!(
        host.workspaces()
            .create_directory(root.path(), "../escaped")
            .is_err()
    );
    let other = host.register_workspace(foreign.path()).unwrap();
    assert!(matches!(
        client
            .request(RequestBody::CreateDirectory(
                sf_protocol::wire::CreateDirectoryRequest {
                    workspace_id: other,
                    path,
                }
            ))
            .unwrap(),
        ResponseBody::Error(_)
    ));
    assert!(!foreign.path().join("wire-folder").exists());
    assert_eq!(
        host.workspaces()
            .list_child_entries(root.path(), None)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn desktop_tree_uses_the_same_workspace_and_file_contract_as_wire_clients() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("src")).unwrap();
    std::fs::create_dir(root.path().join("target")).unwrap();
    std::fs::write(root.path().join("src/main.rs"), "fn main() {}").unwrap();
    std::fs::write(root.path().join("target/generated"), "skip").unwrap();
    std::fs::write(root.path().join("note.md"), "note").unwrap();
    std::fs::write(root.path().join("AGENTS.md"), "agents").unwrap();
    std::fs::write(root.path().join("Cargo.lock"), "lock").unwrap();
    std::fs::write(root.path().join("CONTRIBUTING.md"), "contributing").unwrap();
    let host = BackendHost::start().unwrap();
    let desktop = host.workspaces();
    // 初期取得は root の 1 階層だけ。ディレクトリ先頭・名前は大文字小文字を無視し、
    //除外しない順序を Desktop と wire で共有する。
    let root_entries = desktop.list_child_entries(root.path(), None).unwrap();
    let names: Vec<_> = root_entries
        .iter()
        .map(|entry| entry.relative_path.as_path())
        .collect();
    assert_eq!(
        names,
        vec![
            std::path::Path::new("src"),
            std::path::Path::new("target"),
            std::path::Path::new("AGENTS.md"),
            std::path::Path::new("Cargo.lock"),
            std::path::Path::new("CONTRIBUTING.md"),
            std::path::Path::new("note.md"),
        ]
    );
    assert_eq!(root_entries[0].kind, FileEntryKind::Directory);
    // 展開した directory の子も Host が返す順を正本にする。
    let src = desktop
        .list_child_entries(root.path(), Some(std::path::Path::new("src")))
        .unwrap();
    assert_eq!(src.len(), 1);
    assert_eq!(src[0].relative_path, std::path::Path::new("src/main.rs"));
    assert_eq!(src[0].depth, 1);
    let target = desktop
        .list_child_entries(root.path(), Some(std::path::Path::new("target")))
        .unwrap();
    assert_eq!(target.len(), 1);
    assert_eq!(
        target[0].relative_path,
        std::path::Path::new("target/generated")
    );
    assert_eq!(target[0].depth, 1);
    let client = host.connect(root.path()).unwrap();
    let ResponseBody::FileTree(response) = client
        .request(RequestBody::FileTree(FileTreeRequest {
            workspace_id: client.workspace_id().clone(),
            path: None,
        }))
        .unwrap()
    else {
        panic!("tree response required");
    };
    assert_eq!(response.workspace_id, *client.workspace_id());
    let names: Vec<_> = response
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "src",
            "target",
            "AGENTS.md",
            "Cargo.lock",
            "CONTRIBUTING.md",
            "note.md"
        ]
    );
    assert_eq!(
        host.register_workspace(root.path()).unwrap(),
        *client.workspace_id()
    );
}
#[test]
fn persistent_host_restores_registered_workspaces_and_retains_missing_records() {
    use sf_host_runtime::BackendSession;
    use sf_protocol::wire::{
        RequestBody, RequestEnvelope, RequestId, ResponseBody, SessionId, WorkspaceListRequest,
    };
    let base = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let first_root = base.path().join("first");
    let second_root = base.path().join("second");
    std::fs::create_dir(&first_root).unwrap();
    std::fs::create_dir(&second_root).unwrap();
    let (first, second) = {
        let host =
            sf_host::BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        (
            host.register_workspace(&first_root).unwrap(),
            host.register_workspace(&second_root).unwrap(),
        )
    };
    let list = |host: &sf_host::BackendHost| {
        let session =
            BackendSession::new(SessionId::try_new("registry-test").unwrap(), first.clone())
                .with_user_workspace_listing(true);
        let response = host
            .service()
            .dispatch(
                session,
                RequestEnvelope {
                    request_id: RequestId::try_new("list").unwrap(),
                    body: RequestBody::WorkspaceList(WorkspaceListRequest::default()),
                },
            )
            .unwrap();
        let ResponseBody::WorkspaceList(list) = response.body else {
            panic!("workspace list")
        };
        list.workspaces
            .into_iter()
            .map(|workspace| workspace.workspace_id)
            .collect::<Vec<_>>()
    };
    {
        let host =
            sf_host::BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        let listed = list(&host);
        assert!(listed.contains(&first));
        assert!(listed.contains(&second));
    }
    std::fs::remove_dir(&second_root).unwrap();
    {
        let host =
            sf_host::BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
        let listed = list(&host);
        assert!(listed.contains(&first));
        assert!(!listed.contains(&second));
    }
    // 登録は SQLite に残るため、同じパスを再作成すると同じ ID で復元される。
    std::fs::create_dir(&second_root).unwrap();
    let host = sf_host::BackendHost::start_with_state_directory(state.path().to_owned()).unwrap();
    assert!(list(&host).contains(&second));
}
