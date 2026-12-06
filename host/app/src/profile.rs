use crate::{BackendClient, local::Record};
use host_platform::protect;
use host_remote::{ClientConnectionError, QuicConnectionConfig};
use protocol_wire::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, ToSocketAddrs},
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, Zeroizing};
type Error = Box<dyn std::error::Error + Send + Sync>;

/// 利用者が明示して配布する一回限りの招待。Debugや資格情報の引数渡しは行わない。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostInvitation {
    pub version: u32,
    pub address: SocketAddr,
    pub server_name: String,
    pub certificate: Vec<u8>,
    pub workspace_id: String,
    pub name: String,
    /// 表示用の Host 名。旧形式の招待には無い。
    #[serde(default)]
    pub host_name: String,
    pub token: Vec<u8>,
}
impl Drop for HostInvitation {
    fn drop(&mut self) {
        self.token.zeroize();
    }
}

/// Desktop の接続画面へ出す Host の表示情報。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostProfileInfo {
    pub name: String,
    pub host_id: Option<String>,
}

/// 保存済み profile から Host の表示情報を読む。
pub fn host_profile_info(path: &Path) -> Result<HostProfileInfo, Error> {
    let record = read_profile(path)?;
    Ok(HostProfileInfo {
        name: record.label.clone(),
        host_id: record.host_id.clone(),
    })
}

pub fn write_invitation(path: &Path, invitation: &HostInvitation) -> Result<(), Error> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(path)?;
    serde_json::to_writer(&mut file, invitation)?;
    file.flush()?;
    file.sync_all()?;
    Ok(())
}

/// 同じパスへ書き直す招待。起動ごとに作り直す1回限りのtokenを置き換える。
pub fn write_invitation_replacing(path: &Path, invitation: &HostInvitation) -> Result<(), Error> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    fs::create_dir_all(&directory)?;
    let mut file = tempfile::NamedTempFile::new_in(&directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    serde_json::to_writer(file.as_file_mut(), invitation)?;
    file.as_file_mut().flush()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// 保護済みprofileを読む。パス名を鍵にしているため、別名へ複製すると読めない。
fn read_profile(path: &Path) -> Result<Record, Error> {
    let mut bytes = Zeroizing::new(Vec::new());
    fs::File::open(path)?
        .take(128 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 128 * 1024 {
        return Err("Host情報の上限を超えています".into());
    }
    let key = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or("Host profile名が不正です")?;
    let plaintext = protect(&bytes, key.as_bytes(), true)?;
    let record: Record = serde_json::from_slice(&plaintext)?;
    if record.key != key {
        return Err("Host profileが一致しません".into());
    }
    Ok(record)
}

/// 招待からの初回接続、または保護済みprofileからの再接続を行う。
/// 戻り値は接続port、Client内の仮想root、次回起動で使うprofileの保存先。
pub fn open_host_file(
    path: &Path,
    directory: &Path,
) -> Result<(BackendClient, PathBuf, PathBuf), Error> {
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    let mut bytes = Zeroizing::new(Vec::new());
    fs::File::open(path)?
        .take(128 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 128 * 1024 {
        return Err("Host情報の上限を超えています".into());
    }
    let (record, profile) = if path
        .extension()
        .is_some_and(|extension| extension == "host")
    {
        (read_profile(path)?, path.to_owned())
    } else {
        let invitation = parse_invitation(&bytes)?;
        let key = profile_key(
            invitation.address,
            &invitation.server_name,
            &invitation.workspace_id,
            &invitation.certificate,
        )?;
        let existing = directory.join(format!("{key}.host"));
        // tokenは1回限り。同じHostへ接続済みなら保存済みprofileを再利用する。
        if existing.is_file() {
            // 保存済みprofileで繋げない場合は、新しい招待でのペアリングへ進む。
            let reused = read_profile(&existing).and_then(|record| {
                let root = remote_root(directory, &record)?;
                let config = record.config()?;
                verify_saved_credential(&config)?;
                let backend = BackendClient::remote(root.clone(), config)?;
                Ok((backend, root))
            });
            match reused {
                Ok((backend, root)) => {
                    eprintln!(
                        "保存済みのHost接続profileを使います: {}",
                        existing.display()
                    );
                    return Ok((backend, root, existing));
                }
                Err(error) => eprintln!("保存済みのHost接続profileを使えません: {error}"),
            }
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
            requested_capabilities: crate::supported_capabilities(),
        };
        let mut token = Zeroizing::new([0; 32]);
        token.copy_from_slice(&invitation.token);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let config = runtime.block_on(QuicConnectionConfig::pair(
            invitation.address,
            invitation.server_name.clone(),
            invitation.certificate.clone().into(),
            hello,
            workspace_request(&invitation.workspace_id)?,
            &token,
        ))?;
        let key = profile_key(
            invitation.address,
            &invitation.server_name,
            &invitation.workspace_id,
            &invitation.certificate,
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
            label: invitation.name.clone(),
            host_id: config.host_id.clone(),
            certificate: config.certificate.to_vec(),
            workspace: config
                .workspace_id
                .as_ref()
                .map(|workspace| workspace.as_str().to_owned())
                .unwrap_or_default(),
            client,
            credential: Some(credential.id().as_str().to_owned()),
            secret: Some(credential.secret_bytes().to_vec()),
        };
        let profile = write_profile(directory, &record)?;
        (record, profile)
    };
    let root = remote_root(directory, &record)?;
    let backend = BackendClient::remote(root.clone(), record.config()?)?;
    Ok((backend, root, profile))
}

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
        requested_capabilities: crate::supported_capabilities(),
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
        if !path
            .extension()
            .is_some_and(|extension| extension == "host")
        {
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
fn decode_invite_token(hex: &str, out: &mut [u8; 32]) -> Result<(), Error> {
    if hex.len() != INVITE_TOKEN_HEX_LEN {
        return Err("招待トークンの形式が不正です".into());
    }
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
            .map_err(|_| "招待トークンの形式が不正です")?;
    }
    Ok(())
}

/// 保存済み credential が Host に拒否された場合だけ失敗させる。
///
/// Host へ到達できないだけなら保存済み profile を使い続ける。招待からの
/// ペアリングへ進むのは、credential の失効・期限切れが確定したときだけ。
fn verify_saved_credential(config: &QuicConnectionConfig) -> Result<(), Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    match runtime.block_on(config.verify()) {
        Ok(_) => Ok(()),
        Err(ClientConnectionError::Rejected(reason)) => {
            Err(format!("保存済みcredentialが拒否されました: {reason}").into())
        }
        Err(_) => Ok(()),
    }
}

/// 招待ファイルを読み込み、検証する。
pub fn read_invitation(path: &Path) -> Result<HostInvitation, Error> {
    let mut bytes = Zeroizing::new(Vec::new());
    fs::File::open(path)?
        .take(128 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 128 * 1024 {
        return Err("Host情報の上限を超えています".into());
    }
    parse_invitation(&bytes)
}

fn parse_invitation(bytes: &[u8]) -> Result<HostInvitation, Error> {
    let invitation: HostInvitation = serde_json::from_slice(bytes)?;
    if invitation.version != 1
        || invitation.token.len() != 32
        || invitation.certificate.len() > 64 * 1024
        || invitation.server_name.len() > 253
    {
        return Err("Host招待が不正です".into());
    }
    Ok(invitation)
}

/// 招待の Workspace。空は Host の選択に任せる。
fn workspace_request(value: &str) -> Result<Option<WorkspaceId>, Error> {
    if value.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(WorkspaceId::try_new(value)?))
    }
}

/// 接続先と証明書から profile 名を作る。別 Host・別証明書の profile を混同しない。
///
/// 5 番目は OIDC 用の account。OIDC を削除したので常に `None` だが、ハッシュ入力を
/// 変えると既存 profile のキーが変わり、Desktop の状態ディレクトリ（`views/<key>`）が
/// 移って設定・セッション・会話が読めなくなる。互換のため `None` を残す。
fn profile_key(
    address: SocketAddr,
    server_name: &str,
    workspace_id: &str,
    certificate: &[u8],
) -> Result<String, Error> {
    Ok(format!(
        "remote-{:x}",
        Sha256::digest(serde_json::to_vec(&(
            address,
            server_name,
            workspace_id,
            certificate,
            Option::<&str>::None
        ))?)
    ))
}

fn write_profile(directory: &Path, record: &Record) -> Result<PathBuf, Error> {
    let profile = directory.join(format!("{}.host", record.key));
    let plaintext = Zeroizing::new(serde_json::to_vec(record)?);
    let ciphertext = protect(&plaintext, record.key.as_bytes(), false)?;
    if ciphertext.len() > 128 * 1024 {
        return Err("Host情報の上限を超えています".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(&ciphertext)?;
    file.as_file().sync_all()?;
    file.persist(&profile)?;
    Ok(profile)
}

fn remote_root(directory: &Path, record: &Record) -> Result<PathBuf, Error> {
    let label = record
        .label
        .chars()
        .take(80)
        .map(|character| {
            if character.is_control() || "\\/:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect::<String>();
    let label = if label.trim_matches([' ', '.']).is_empty() {
        "Remote".to_owned()
    } else {
        label
    };
    let root = directory.join("remote").join(&record.key).join(label);
    if root.is_absolute() {
        Ok(root)
    } else {
        Ok(std::env::current_dir()?.join(root))
    }
}

#[cfg(test)]
mod tests;
