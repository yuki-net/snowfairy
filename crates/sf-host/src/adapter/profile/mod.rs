use crate::{BackendClient, adapter::local::Record};
use sf_host_platform::protect;
use sf_host_remote::{ConnectionError as ClientConnectionError, QuicConnectionConfig};
use sf_protocol::wire::*;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, ToSocketAddrs},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;
type Error = Box<dyn std::error::Error + Send + Sync>;

/// Desktop の接続画面へ出す Host の表示情報。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostProfileInfo {
    pub name: String,
    pub host_id: Option<String>,
    /// 表示用の接続先。保存済み profile の接続先をポート込みで持つ。
    pub address: Option<String>,
}

/// 保存済み profile から Host の表示情報を読む。
pub fn host_profile_info(path: &Path) -> Result<HostProfileInfo, Error> {
    let record = read_profile(path)?;
    Ok(HostProfileInfo {
        name: record.label.clone(),
        host_id: record.host_id.clone(),
        address: Some(record.address.to_string()),
    })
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

/// 保存済みprofileから再接続する。
/// 戻り値は接続済みのClient、Client内の仮想root、次回起動で使うprofileの保存先。
///
/// パス名を鍵にした保護済みprofileだけを受け付ける。初回のペアリングは招待リンクだけで行う。
pub fn open_host_file(
    path: &Path,
    directory: &Path,
) -> Result<(BackendClient, PathBuf, PathBuf), Error> {
    if path.extension().is_none_or(|extension| extension != "host") {
        return Err("Host接続profileではありません".into());
    }
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    let record = read_profile(path)?;
    let root = remote_root(directory, &record)?;
    let backend = BackendClient::remote(root.clone(), record.config()?)?;
    Ok((backend, root, path.to_owned()))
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

mod invite;
pub use invite::open_invite_link;

#[cfg(test)]
mod tests;
