use super::*;

/// profile は再接続に使い、初回接続は招待リンクだけが行う。
/// 旧形式の招待ファイルと招待 URL のファイルは profile として開けない。
#[test]
fn open_host_file_accepts_only_protected_profiles() {
    let state = tempfile::tempdir().unwrap();
    let profiles = state.path().join("profiles");
    let invitation = state.path().join("desktop.json");
    fs::write(
        &invitation,
        r#"{"version":1,"address":"127.0.0.1:4443","token":[0,0,0,0]}"#,
    )
    .unwrap();
    assert!(open_host_file(&invitation, &profiles).is_err());
    let link = state.path().join("desktop.url");
    fs::write(
        &link,
        format!(
            "snowfairy://connect?host=127.0.0.1:4443&token={}&sha256={}\n",
            "ab".repeat(32),
            "cd".repeat(32)
        ),
    )
    .unwrap();
    assert!(open_host_file(&link, &profiles).is_err());
    assert!(!profiles.exists(), "拒否した接続先の保存先を作らない");

    // 保存済み profile は今までどおり開く。
    fs::create_dir_all(&profiles).unwrap();
    let path = write_profile(&profiles, &record()).unwrap();
    let (_, root, profile) = open_host_file(&path, &profiles).unwrap();
    assert_eq!(profile, path);
    assert!(root.ends_with("RemoteProject"));
}

/// profile の保存先 key は address・server name・certificate で決まる。
/// 別の Host（証明書が違う）の招待は別 profile になるため、既存 profile へ流用できない。
#[test]
fn profile_key_binds_the_host_identity() {
    let address: std::net::SocketAddr = "127.0.0.1:4443".parse().unwrap();
    let base = profile_key(address, "localhost", "workspace-1", &[1, 2, 3]).unwrap();
    assert_eq!(
        base,
        profile_key(address, "localhost", "workspace-1", &[1, 2, 3]).unwrap()
    );
    assert_ne!(
        base,
        profile_key(address, "localhost", "workspace-1", &[4, 5, 6]).unwrap(),
        "証明書が違う Host は別の profile key になる"
    );
    assert_ne!(
        base,
        profile_key(address, "other-host", "workspace-1", &[1, 2, 3]).unwrap()
    );
    assert_ne!(
        base,
        profile_key(
            "127.0.0.1:4444".parse().unwrap(),
            "localhost",
            "workspace-1",
            &[1, 2, 3]
        )
        .unwrap()
    );
}

/// 保存済み profile の例。Workspace を固定するので接続を試みない。
fn record() -> Record {
    let address: std::net::SocketAddr = "127.0.0.1:4443".parse().unwrap();
    let certificate = vec![1, 2, 3];
    Record {
        version: 1,
        key: profile_key(address, "localhost", "workspace-1", &certificate).unwrap(),
        pid: 0,
        started_at: None,
        managed_lease: false,
        address,
        server_name: "localhost".to_owned(),
        label: "RemoteProject".to_owned(),
        host_id: Some("host-1".to_owned()),
        certificate,
        workspace: "workspace-1".to_owned(),
        client: "desktop-1".to_owned(),
        credential: Some("00000000000000000000000000000000".to_owned()),
        secret: Some(vec![7; 32]),
    }
}

/// 保護済み profile は平文で書かれず、壊れた profile は読み込みを拒否する。
#[test]
fn protected_profile_is_encrypted_at_rest_and_corruption_is_rejected() {
    let state = tempfile::tempdir().unwrap();
    let profiles = state.path().join("profiles");
    fs::create_dir_all(&profiles).unwrap();
    let path = write_profile(&profiles, &record()).unwrap();
    let stored = fs::read(&path).unwrap();
    #[cfg(windows)]
    assert_ne!(stored.first(), Some(&b'{'));
    assert!(
        !stored
            .windows(b"RemoteProject".len())
            .any(|window| window == b"RemoteProject"),
        "profile は暗号化されたまま保存される"
    );
    let restored = read_profile(&path).unwrap();
    assert_eq!(restored.client, "desktop-1");
    assert_eq!(restored.host_id.as_deref(), Some("host-1"));

    fs::write(&path, b"corrupt data").unwrap();
    assert!(read_profile(&path).is_err());
    assert!(host_profile_info(&path).is_err());
}

#[test]
fn invite_link_token_is_32_bytes_of_hex() {
    let mut out = [0u8; 32];
    super::invite::decode_invite_token(&"ab".repeat(32), &mut out).expect("64 桁 hex は通る");
    assert_eq!(out, [0xab; 32]);
    // 長さと文字種の違う値は弾く。
    assert!(super::invite::decode_invite_token(&"ab".repeat(31), &mut out).is_err());
    assert!(super::invite::decode_invite_token(&"zz".repeat(32), &mut out).is_err());
}

#[test]
fn invite_link_requires_the_scheme_and_every_field() {
    let token = "ab".repeat(32);
    let sha256 = "cd".repeat(32);
    let directory = tempfile::tempdir().unwrap();
    // 形式の不正はネットワークへ出る前に弾く。
    for link in [
        format!("connect?host=127.0.0.1:4787&token={token}&sha256={sha256}"),
        format!("snowfairy://connect?host=127.0.0.1:4787&token={token}"),
        "#/connect?host=127.0.0.1:4787&token=short&sha256=cd".to_owned(),
    ] {
        assert!(
            super::open_invite_link(&link, directory.path()).is_err(),
            "{link}"
        );
    }
}
