use super::*;

/// 発行前は loopback だけを案内し、発行すると外部待受の候補が増えて URL がそこを指す。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invite_opens_an_external_listener_and_the_url_names_it() {
    let fixture = Fixture::new().await;
    assert_eq!(
        fixture.addresses().await,
        vec![fixture.loopback_address.to_string()],
        "発行前は loopback だけを案内する"
    );
    if sf_host::local_interfaces().is_empty() {
        // NIC を持たない環境では案内できる接続先が無い。ここだけ環境に依存する。
        return;
    }
    let ResponseBody::HostInvite(invite) = fixture.invite().await else {
        panic!("招待を発行できない");
    };
    let external = fixture
        .listener
        .listening_address()
        .expect("外部待受が開く");
    assert!(
        external.ip().is_unspecified(),
        "bind アドレスは招待に載せない"
    );
    let parsed = InviteFragment::parse(&invite.url).unwrap();
    let named: SocketAddr = parsed.host().parse().unwrap();
    assert_eq!(named.port(), external.port(), "外部待受を指す");
    assert!(!named.ip().is_loopback(), "loopback を招待に載せない");
    assert_eq!(parsed.sha256(), fixture.invitation.certificate_sha256());
    assert!(invite.expires_at > unix_now(), "token の期限を持つ");
    // 公開中の候補は、外部待受のポートを持つ NIC の非 loopback アドレスだけになる。
    let addresses = fixture.addresses().await;
    let expected = sf_protocol::network::ordered_addresses(sf_host::local_interfaces())
        .into_iter()
        .map(|(_, ip)| SocketAddr::new(IpAddr::V4(ip), external.port()).to_string())
        .collect::<Vec<_>>();
    assert_eq!(addresses, expected, "公開中の候補は外部待受のもの");
    assert_eq!(addresses[0], parsed.host(), "先頭の候補を招待に使う");
}
