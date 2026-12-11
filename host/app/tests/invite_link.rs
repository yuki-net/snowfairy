//! 招待リンクからの接続が、証明書の指紋一致を条件に成立することを確かめる。

use host_app::BackendHost;
use host_remote::*;
use sf_protocol::wire::*;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

/// 指紋が一致すれば繋がり、1 文字でも違えば繋がらず profile も残さない。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invite_link_pairs_only_when_the_fingerprint_matches() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let host = BackendHost::start().unwrap();
    let workspace = host.register_workspace(root.path()).unwrap();
    let auth = Arc::new(Mutex::new(RemoteAuth::system(
        AuthConfig::new(
            PairingLifetime::new(300).unwrap(),
            CredentialLifetime::new(3600).unwrap(),
        ),
        AuthPolicy::new(host_app::supported_capabilities()),
    )));
    auth.lock().unwrap().enable();
    let token = auth
        .lock()
        .unwrap()
        .begin_pairing(workspace.clone())
        .unwrap();
    let certified =
        rcgen::generate_simple_self_signed(vec![INVITE_SERVER_NAME.to_owned()]).unwrap();
    let certificate = certified.cert.der().clone();
    let tls = tls13_server_config(
        vec![certificate.clone()],
        rustls::pki_types::PrivateKeyDer::Pkcs8(certified.signing_key.serialize_der().into()),
    )
    .unwrap();
    let server = QuicServer::bind(
        "127.0.0.1:0".parse().unwrap(),
        tls,
        auth,
        Arc::new(BackendRemoteHandler::new(host.service())),
        RemoteLimits::default(),
    )
    .await
    .unwrap();
    let address = server.listening_address().unwrap();
    let fingerprint = format!("{:x}", Sha256::digest(&certificate));
    let token_hex = token
        .secret_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let directory = state.path().join("hosts");

    // 1 文字でも違えば接続しない。profile も書かない。
    let wrong = format!(
        "snowfairy://connect?host={address}&token={token_hex}&sha256={}",
        "0".repeat(64)
    );
    let wrong_directory = directory.clone();
    let rejected =
        tokio::task::spawn_blocking(move || host_app::open_invite_link(&wrong, &wrong_directory))
            .await
            .unwrap();
    assert!(
        rejected.is_err(),
        "指紋が一致しないリンクで接続してはいけない"
    );
    let profiles = std::fs::read_dir(&directory)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|value| value == "host")
                })
                .count()
        })
        .unwrap_or_default();
    assert_eq!(profiles, 0, "失敗した接続で profile を残してはいけない");

    // 正しい指紋なら繋がり、profile を保存する。
    let link = format!("snowfairy://connect?host={address}&token={token_hex}&sha256={fingerprint}");
    let ok_directory = directory.clone();
    let paired =
        tokio::task::spawn_blocking(move || host_app::open_invite_link(&link, &ok_directory))
            .await
            .unwrap();
    let (_, _, profile) = paired.expect("指紋が一致すれば接続できる");
    assert!(profile.is_file(), "接続できたら profile を保存する");
}
