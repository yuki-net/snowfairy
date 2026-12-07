//! 招待リンクからの初回接続。指紋の照合と profile の保存だけを扱う。

use super::*;

/// 招待リンク（`snowfairy://connect?…`）から初回接続する。
///
/// リンクは証明書ではなく SHA-256 指紋だけを運ぶため、接続前に Host の証明書を
/// 受け取り、指紋が一致したときだけペアリングして profile を保存する。
/// 期待は接続先・server name・Workspace・証明書だけで作るので、保存済み profile が
/// あれば同じ profile を再利用する。
pub fn open_invite_link(
    link: &str,
    directory: &Path,
) -> Result<(BackendClient, PathBuf, PathBuf), Error> {
    let invite = InviteFragment::parse(link)?;
    // 名前解決の候補はすべて試す。IPv6 が先に返っても到達できる方へ繋ぐ。
    let addresses = invite.host().to_socket_addrs()?.collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err("招待の接続先を解決できません".into());
    }
    let mut token = Zeroizing::new([0u8; 32]);
    decode_invite_token(invite.token(), &mut token)?;
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    let mut random = [0u8; 16];
    getrandom::fill(&mut random)?;
    let client = format!(
        "desktop-{}",
        random
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    let hello = HelloRequest {
        protocol: ProtocolRange::exact(CURRENT_PROTOCOL),
        client_id: ClientId::try_new(&client)?,
        client_name: protocol_types::app_identity::DESKTOP
            .hello_client_name()
            .to_owned(),
        client_kind: ClientKind::Desktop,
        // 所有者として繋ぐ Desktop は、接続中の Host の設定ページから招待の発行と端末の
        // 失効を行う。可否は接続先の `AuthPolicy` が決める。
        requested_capabilities: crate::owner_capabilities(),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    // 指紋が一致しなければここで失敗する。profile は保存しない。
    let mut connected = None;
    let mut last_error = None;
    for address in addresses {
        // token は 1 回限り。同じ Host へ接続済みなら保存済み profile を再利用する。
        if let Some(reused) = reuse_saved_profile(directory, address, INVITE_SERVER_NAME)? {
            return Ok(reused);
        }
        match runtime.block_on(QuicConnectionConfig::pair_with_fingerprint(
            address,
            INVITE_SERVER_NAME.to_owned(),
            invite.sha256(),
            hello.clone(),
            None,
            &token,
        )) {
            Ok(config) => {
                connected = Some(config);
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let Some(config) = connected else {
        let message = last_error.map_or_else(
            || "招待の接続先へ接続できません".to_owned(),
            |error| format!("Host接続に失敗しました: {error}"),
        );
        return Err(message.into());
    };
    let workspace = config
        .workspace_id
        .as_ref()
        .map(|workspace| workspace.as_str().to_owned())
        .unwrap_or_default();
    let key = profile_key(
        config.address,
        &config.server_name,
        &workspace,
        &config.certificate,
    )?;
    let credential = &config.credential;
    let record = Record {
        version: 1,
        key,
        pid: 0,
        started_at: None,
        managed_lease: false,
        address: config.address,
        server_name: config.server_name.clone(),
        label: invite.host().to_owned(),
        host_id: config.host_id.clone(),
        certificate: config.certificate.to_vec(),
        workspace,
        client,
        credential: Some(credential.id().as_str().to_owned()),
        secret: Some(credential.secret_bytes().to_vec()),
    };
    let profile = write_profile(directory, &record)?;
    let root = remote_root(directory, &record)?;
    let backend = BackendClient::remote(root.clone(), record.config()?)?;
    Ok((backend, root, profile))
}

/// 同じ接続先の保存済み profile を再利用する。
///
/// 招待の token は Host が 1 回だけ消費するため、同じリンクを開き直したときは
/// 再ペアリングせず、保存済み credential で繋ぐ。
fn reuse_saved_profile(
    directory: &Path,
    address: SocketAddr,
    server_name: &str,
) -> Result<Option<(BackendClient, PathBuf, PathBuf)>, Error> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Ok(None);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "host") {
            continue;
        }
        let Ok(record) = read_profile(&path) else {
            continue;
        };
        if record.address != address || record.server_name != server_name {
            continue;
        }
        let root = remote_root(directory, &record)?;
        let config = record.config()?;
        verify_saved_credential(&config)?;
        let backend = BackendClient::remote(root.clone(), config)?;
        eprintln!("保存済みのHost接続profileを使います: {}", path.display());
        return Ok(Some((backend, root, path)));
    }
    Ok(None)
}

/// 64 桁 hex の token を復号する。
pub(super) fn decode_invite_token(hex: &str, out: &mut [u8; 32]) -> Result<(), Error> {
    if hex.len() != INVITE_TOKEN_HEX_LEN {
        return Err("招待トークンの形式が不正です".into());
    }
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
            .map_err(|_| "招待トークンの形式が不正です")?;
    }
    Ok(())
}
