//! 招待に載せる Host 側の材料と、招待 URL の受け渡し。
//!
//! 接続先の候補は待受開始後に確定するため、材料は待受後に埋める。封筒（リンク）の
//! 組み立ては Host が行い、値の出所はここ 1 箇所に保つ。

use std::{
    io::Write,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use host_remote::PairingToken;
use protocol_wire::InviteFragment;
use sha2::{Digest, Sha256};

/// 証明書の SAN と揃える、Client が検証する server_name。
const SERVER_NAME: &str = protocol_wire::INVITE_SERVER_NAME;

/// 招待に載せる値。
pub struct InvitationMaterial {
    /// 待受開始後に確定する接続先の候補。先頭が推奨。最初の値を保持する。
    addresses: OnceLock<Vec<SocketAddr>>,
    server_name: String,
    certificate_sha256: String,
}

impl InvitationMaterial {
    pub fn new(certificate: &[u8]) -> Self {
        Self {
            addresses: OnceLock::new(),
            server_name: SERVER_NAME.to_owned(),
            certificate_sha256: format!("{:x}", Sha256::digest(certificate)),
        }
    }

    /// 待受開始後に接続先の候補を確定する。確定済みなら何もしない。
    pub fn settle(&self, addresses: Vec<SocketAddr>) {
        let _ = self.addresses.set(addresses);
    }

    /// 接続先の候補（先頭が推奨）。待受開始前は `None`。
    pub fn addresses(&self) -> Option<&[SocketAddr]> {
        self.addresses.get().map(Vec::as_slice)
    }

    /// 既定の接続先。待受開始前は `None`。
    pub fn address(&self) -> Option<SocketAddr> {
        self.addresses()
            .and_then(|addresses| addresses.first().copied())
    }

    pub fn server_name(&self) -> &str {
        &self.server_name
    }

    pub fn certificate_sha256(&self) -> &str {
        &self.certificate_sha256
    }

    /// 接続先と token から招待 URL を組む。
    ///
    /// 接続先は候補から選ぶ。`None` は推奨順の先頭。候補に無い接続先は拒否する。
    pub fn invite_url(
        &self,
        requested: Option<&str>,
        token: &PairingToken,
    ) -> Result<String, InviteUrlError> {
        let address = self.resolve_address(requested)?;
        // 候補は SocketAddr 由来、token は 32 バイトなので、組めないのは候補外の指定だけ。
        InviteFragment::new(
            address.to_string(),
            hex(token.secret_bytes()),
            self.certificate_sha256.as_str(),
        )
        .map(|fragment| fragment.url())
        .map_err(|_| InviteUrlError::UnknownAddress)
    }

    /// 招待に載せる接続先を決める。候補外と未待受を弾く。
    ///
    /// token を発行する前に呼べるように分けてある。組めない URL のために token を
    /// 消費すると、その token が期限まで保留枠に残る。
    pub fn resolve_address(&self, requested: Option<&str>) -> Result<SocketAddr, InviteUrlError> {
        let Some(addresses) = self.addresses() else {
            return Err(InviteUrlError::NotListening);
        };
        match requested {
            Some(requested) => addresses
                .iter()
                .find(|address| address.to_string() == requested)
                .copied(),
            None => addresses.first().copied(),
        }
        .ok_or(InviteUrlError::UnknownAddress)
    }
}

/// 招待 URL を 1 行だけ書く。同じパスへは書き直し、起動ごとの token を置き換える。
///
/// token を含むため所有者だけが読める権限で作る。rename で置き換えるので、書きかけの
/// 内容を読ませない。
pub fn write_invite_url_replacing(
    path: &Path,
    url: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    std::fs::create_dir_all(&directory)?;
    let mut file = tempfile::NamedTempFile::new_in(&directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    writeln!(file.as_file_mut(), "{url}")?;
    file.as_file_mut().flush()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// 招待 URL を組めない理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteUrlError {
    /// 待受が始まっておらず、接続先の候補が無い。
    NotListening,
    /// 候補に無い接続先。
    UnknownAddress,
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(encoded, "{byte:02x}").expect("string formatting");
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settled() -> InvitationMaterial {
        let material = InvitationMaterial::new(b"certificate");
        material.settle(vec![
            "100.64.1.23:4787".parse().unwrap(),
            "192.168.1.5:4787".parse().unwrap(),
        ]);
        material
    }

    #[test]
    fn material_keeps_the_first_settled_addresses_and_the_fingerprint() {
        let material = InvitationMaterial::new(b"certificate");
        assert_eq!(material.addresses(), None);
        assert_eq!(material.address(), None);
        material.settle(vec!["100.64.1.23:4787".parse().unwrap()]);
        material.settle(vec!["127.0.0.1:1".parse().unwrap()]);
        assert_eq!(
            material.addresses().unwrap(),
            ["100.64.1.23:4787".parse::<SocketAddr>().unwrap()]
        );
        assert_eq!(
            material.certificate_sha256(),
            format!("{:x}", Sha256::digest(b"certificate"))
        );
        assert_eq!(material.certificate_sha256().len(), 64);
        assert_eq!(material.server_name(), "snowfairy-host");
    }

    /// 招待 URL のファイルは 1 行で、起動ごとに同じパスへ書き直す。
    #[test]
    fn invite_url_file_is_one_line_and_replaced() {
        let state = tempfile::tempdir().unwrap();
        let path = state.path().join("dev").join("desktop.url");
        let first = "snowfairy://connect?host=127.0.0.1:4787&token=aa&sha256=bb";
        write_invite_url_replacing(&path, first).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("{first}\n")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "token を含むので所有者だけが読める");
        }
        let second = "snowfairy://connect?host=127.0.0.1:4787&token=cc&sha256=bb";
        write_invite_url_replacing(&path, second).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("{second}\n")
        );
    }

    #[test]
    fn invite_url_names_the_chosen_candidate_and_the_fingerprint() {
        let material = settled();
        let mut secret = [7; 32];
        let token = PairingToken::from_secret_bytes(&mut secret);
        // 接続先を省いたら推奨順の先頭。
        let url = material.invite_url(None, &token).unwrap();
        assert_eq!(
            url,
            format!(
                "snowfairy://connect?host=100.64.1.23:4787&token={}&sha256={}",
                "07".repeat(32),
                material.certificate_sha256()
            )
        );
        let parsed = InviteFragment::parse(&url).unwrap();
        assert_eq!(parsed.host(), "100.64.1.23:4787");
        assert_eq!(parsed.sha256(), material.certificate_sha256());
        // 候補の 2 番目も指定できる。
        assert!(
            material
                .invite_url(Some("192.168.1.5:4787"), &token)
                .unwrap()
                .contains("host=192.168.1.5:4787&")
        );
        // 候補に無い接続先は拒否する。
        assert_eq!(
            material.invite_url(Some("10.0.0.1:4787"), &token),
            Err(InviteUrlError::UnknownAddress)
        );
        // 待受開始前は接続先が決まらない。
        let listening = InvitationMaterial::new(b"certificate");
        assert_eq!(
            listening.invite_url(None, &token),
            Err(InviteUrlError::NotListening)
        );
    }
}
