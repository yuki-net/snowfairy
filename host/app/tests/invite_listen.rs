//! 招待で開く loopback 以外の待受のライフサイクル。
//!
//! 候補の一覧を求めると外部待受が開き、NIC の候補が返る。発行した token の期限または
//! 使用後に閉じるが、接続中の Session は切らない。

use host_app::{BackendHost, HostRemoteHandler, InvitationMaterial, InviteListener};
use host_remote::*;
use protocol_wire::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct Fixture {
    _root: tempfile::TempDir,
    _state: tempfile::TempDir,
    workspace: WorkspaceId,
    auth: SharedRemoteAuth,
    cert: CertificateDer<'static>,
    limits: RemoteLimits,
    invitation: Arc<InvitationMaterial>,
    listener: Arc<InviteListener>,
    handler: Arc<HostRemoteHandler>,
    // 製品起動と同じく、loopback の待受は開いたまま維持する。
    loopback: RemoteServers,
}

impl Fixture {
    async fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let host = BackendHost::start_with_state_directory(state.path().to_path_buf()).unwrap();
        let workspace = host.register_workspace(root.path()).unwrap();
        let mut auth = RemoteAuth::system(
            AuthConfig::new(
                PairingLifetime::new(300).unwrap(),
                CredentialLifetime::new(3600).unwrap(),
            ),
            AuthPolicy::new(capabilities()),
        );
        auth.set_workspace_resolver(Arc::new(host.clone()));
        auth.enable();
        let auth = Arc::new(Mutex::new(auth));
        let certified = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
        let cert = certified.cert.der().clone();
        let tls = tls13_server_config(
            vec![cert.clone()],
            PrivateKeyDer::Pkcs8(certified.signing_key.serialize_der().into()),
        )
        .unwrap();
        let limits = RemoteLimits::default();
        let invitation = Arc::new(InvitationMaterial::new(cert.as_ref()));
        let listener = Arc::new(InviteListener::new(
            tls.clone(),
            auth.clone(),
            limits,
            invitation.clone(),
        ));
        let handler = Arc::new(
            HostRemoteHandler::new(host.clone())
                .with_auth(auth.clone())
                .with_invitation(invitation.clone())
                .with_listener(listener.clone()),
        );
        listener.attach(handler.clone());
        // 製品起動と同じく、loopback の待受は開いたまま維持する。
        let loopback = RemoteServers::bind(
            "127.0.0.1:0".parse().unwrap(),
            tls,
            auth.clone(),
            handler.clone(),
            limits,
        )
        .await
        .unwrap();
        let loopback_address = loopback.listening_address().unwrap();
        invitation.settle(vec![loopback_address]);
        Self {
            _root: root,
            _state: state,
            workspace,
            auth,
            cert,
            limits,
            invitation,
            listener,
            handler,
            loopback,
        }
    }

    fn grant(&self) -> SessionGrant {
        let mut auth = self.auth.lock().unwrap();
        let token = auth
            .begin_user_session_pairing(self.workspace.clone())
            .unwrap();
        let mut identity = hello("test-client");
        identity.requested_capabilities = capabilities();
        auth.complete_pairing_and_authenticate(&token, &identity, None, &capabilities())
            .unwrap()
            .1
    }

    async fn send(&self, body: RequestBody) -> ResponseBody {
        self.handler
            .handle(
                self.grant(),
                RequestEnvelope {
                    request_id: RequestId::try_new("request").unwrap(),
                    body,
                },
            )
            .await
            .body
    }

    /// `host.addresses.list` が返す候補。
    async fn addresses(&self) -> Vec<String> {
        match self
            .send(RequestBody::HostAddressList(HostAddressListRequest {}))
            .await
        {
            ResponseBody::HostAddressList(response) => response.addresses,
            other => panic!("unexpected response: {other:?}"),
        }
    }

    async fn invite(&self) -> ResponseBody {
        self.send(RequestBody::HostInvite(HostInviteRequest { address: None }))
            .await
    }

    async fn connect(&self, port: u16) -> QuicClient {
        QuicClient::connect(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
            "localhost",
            self.cert.clone(),
            self.limits,
        )
        .await
        .unwrap()
    }
}

fn capabilities() -> CapabilitySet {
    CapabilitySet::try_new(
        host_app::supported_capabilities()
            .iter()
            .cloned()
            .chain([CapabilityId::try_new(capability::HOST_MANAGE).unwrap()]),
    )
    .unwrap()
}

fn hello(id: &str) -> HelloRequest {
    HelloRequest {
        protocol: ProtocolRange::exact(CURRENT_PROTOCOL),
        client_id: ClientId::try_new(id).unwrap(),
        client_name: id.to_owned(),
        client_kind: ClientKind::Desktop,
        requested_capabilities: host_app::supported_capabilities(),
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

async fn receive(client: &mut QuicClient) -> ServerMessage {
    tokio::time::timeout(Duration::from_secs(10), client.recv())
        .await
        .unwrap()
        .unwrap()
}

async fn request(client: &mut QuicClient, body: RequestBody) -> ResponseBody {
    let id = RequestId::try_new("external-request").unwrap();
    client
        .send(&ClientMessage::Request(RequestEnvelope {
            request_id: id.clone(),
            body,
        }))
        .await
        .unwrap();
    loop {
        match receive(client).await {
            ServerMessage::Response(response) => {
                assert_eq!(response.request_id, id);
                return response.body;
            }
            ServerMessage::Event(_) => {}
            _ => panic!("unexpected message"),
        }
    }
}

/// 監視の間隔より十分に待ち、待受が閉じたかを返す。
async fn wait_until_closed(listener: &InviteListener) -> bool {
    for _ in 0..40 {
        if listener.listening_address().is_none() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    false
}

/// 候補の一覧を求めると外部待受が開き、発行した URL がその候補を指す。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invite_opens_an_external_listener_and_the_url_names_it() {
    let fixture = Fixture::new().await;
    // 一覧は待受の port を載せるため、求めた時点で開く。
    let listed = fixture.addresses().await;
    if host_app::local_interfaces().is_empty() {
        // NIC を持たない環境では案内できる接続先が無い。ここだけ環境に依存する。
        assert!(listed.is_empty(), "案内できる接続先が無い: {listed:?}");
        return;
    }
    let external = fixture
        .listener
        .listening_address()
        .expect("一覧を求めた時点で外部待受が開く");
    assert!(
        external.ip().is_unspecified(),
        "bind アドレスは候補に載せない"
    );
    let expected = protocol_types::network::ordered_addresses(host_app::local_interfaces())
        .into_iter()
        .map(|(_, ip)| SocketAddr::new(IpAddr::V4(ip), external.port()).to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        listed, expected,
        "候補は外部待受の port を持つ NIC のアドレス"
    );
    let ResponseBody::HostInvite(invite) = fixture.invite().await else {
        panic!("招待を発行できない");
    };
    let parsed = InviteFragment::parse(&invite.url).unwrap();
    let named: SocketAddr = parsed.host().parse().unwrap();
    assert_eq!(named.port(), external.port(), "外部待受を指す");
    assert!(!named.ip().is_loopback(), "loopback を招待に載せない");
    assert_eq!(parsed.sha256(), fixture.invitation.certificate_sha256());
    assert!(invite.expires_at > unix_now(), "token の期限を持つ");
    assert_eq!(listed[0], parsed.host(), "先頭の候補を招待に使う");
}

/// 期限を過ぎたら待受を閉じる。次の一覧で開き直せる。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_external_listener_closes_after_the_token_expires() {
    let fixture = Fixture::new().await;
    fixture.listener.open().await.unwrap();
    let external = fixture
        .listener
        .listening_address()
        .expect("外部待受が開く");
    // ブラウザー向けの TCP 待受も同じ寿命で開く。
    let probe = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, external.port())).await;
    assert!(probe.is_ok(), "Web 配信の TCP も開く");
    drop(probe);
    // 期限切れの token として扱う。
    fixture.listener.arm_until(unix_now());
    assert!(
        wait_until_closed(&fixture.listener).await,
        "期限を過ぎたら閉じる"
    );
    assert!(
        tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, external.port()))
            .await
            .is_err(),
        "Web 配信の TCP も閉じる"
    );
    // 一覧は開き直すため、閉じたことを直接確かめてから次を求める。
    assert!(
        fixture.listener.listening_address().is_none(),
        "閉じたあとは待ち受けない"
    );
    let reopened = fixture.addresses().await;
    let external = fixture.listener.listening_address();
    assert!(external.is_some(), "次の一覧で開き直せる");
    if host_app::local_interfaces().is_empty() {
        assert!(reopened.is_empty(), "案内できる接続先が無い");
    } else {
        assert!(
            reopened.iter().all(|address| !address.starts_with("127.")),
            "開き直した候補は loopback ではない: {reopened:?}"
        );
    }
}

/// 期限が来ても、接続中の Session を切らずにその接続が終わるまで待つ。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connected_session_survives_until_it_ends() {
    let fixture = Fixture::new().await;
    fixture.listener.open().await.unwrap();
    let external = fixture
        .listener
        .listening_address()
        .expect("外部待受が開く");
    let mut client = fixture.connect(external.port()).await;
    // 外部待受経由でペアリングする。以後この待受は使用済みになる。
    let token = fixture
        .auth
        .lock()
        .unwrap()
        .begin_pairing(fixture.workspace.clone())
        .unwrap();
    client
        .send(&ClientMessage::Auth(AuthRequest::pairing_token(
            hello("external"),
            None,
            token.secret_bytes(),
        )))
        .await
        .unwrap();
    assert!(matches!(
        receive(&mut client).await,
        ServerMessage::Accepted(_)
    ));
    // 期限を過ぎても、この待受経由の接続が残っている間は閉じない。
    fixture.listener.arm_until(unix_now());
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(
        fixture.listener.listening_address().is_some(),
        "接続中の Session を切らない"
    );
    assert!(
        matches!(
            request(
                &mut client,
                RequestBody::WorkspaceList(WorkspaceListRequest {}),
            )
            .await,
            ResponseBody::WorkspaceList(_)
        ),
        "閉じる判断のあとも Session は生きている"
    );
    // 接続が終われば、使用済みの待受は閉じる。
    drop(client);
    assert!(
        wait_until_closed(&fixture.listener).await,
        "接続が無くなったら閉じる"
    );
    assert!(
        fixture.listener.listening_address().is_none(),
        "閉じたあとは待ち受けない"
    );
    assert_eq!(
        fixture.loopback.active_connections(),
        0,
        "loopback の待受は維持したまま"
    );
}
