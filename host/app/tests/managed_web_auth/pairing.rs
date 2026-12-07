use host_remote::*;
use protocol_wire::*;
use sha2::Digest;
use std::net::SocketAddr;

use super::support::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn managed_host_persists_web_pairing_and_revocation_across_crashes() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let host = ManagedHost::start(root.path(), state.path());
    let mut owner = host.owner().await;
    // 候補を求めた時点で外部待受が開き、loopback 以外の接続先を案内する。
    let ResponseBody::HostAddressList(listed) = request(
        &mut owner,
        "addresses-before-invite",
        RequestBody::HostAddressList(HostAddressListRequest {}),
    )
    .await
    else {
        panic!("addresses")
    };
    if host_app::local_interfaces().is_empty() {
        assert!(listed.addresses.is_empty(), "案内できる接続先が無い");
    } else {
        assert!(
            !listed.addresses.contains(&host.web_address().to_string()),
            "公開中は loopback を候補にしない: {:?}",
            listed.addresses
        );
        assert!(
            listed.addresses.iter().all(|address| !address
                .parse::<SocketAddr>()
                .unwrap()
                .ip()
                .is_loopback()),
            "loopback 以外の接続先を返す: {:?}",
            listed.addresses
        );
    }
    let ResponseBody::HostInvite(invite) = request(
        &mut owner,
        "invite",
        RequestBody::HostInvite(HostInviteRequest::default()),
    )
    .await
    else {
        panic!("invite")
    };
    let fragment = InviteFragment::parse(&invite.url).expect("invite url");
    // 招待は招待のために開いた loopback 以外の待受を指し、証明書の指紋は提示した DER と一致する。
    let external: SocketAddr = fragment.host().parse().expect("招待の接続先");
    assert!(
        !external.ip().is_loopback(),
        "loopback を招待に載せない: {}",
        fragment.host()
    );
    let ResponseBody::HostAddressList(addresses) = request(
        &mut owner,
        "addresses",
        RequestBody::HostAddressList(HostAddressListRequest {}),
    )
    .await
    else {
        panic!("addresses")
    };
    assert_eq!(
        addresses.addresses.first().map(String::as_str),
        Some(fragment.host()),
        "先頭の候補を招待に使う"
    );
    assert!(
        addresses.addresses.iter().all(|address| address
            .parse::<SocketAddr>()
            .is_ok_and(|address| address.port() == external.port())),
        "候補は外部待受のポートを使う: {addresses:?}"
    );
    assert!(
        !addresses
            .addresses
            .contains(&host.web_address().to_string()),
        "公開中は loopback を候補にしない"
    );
    assert_eq!(
        fragment.sha256(),
        format!("{:x}", sha2::Sha256::digest(host.certificate()))
    );
    assert!(invite.expires_at > 0);
    let mut token = zeroize::Zeroizing::new([0u8; 32]);
    for (i, byte) in token.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&fragment.token()[i * 2..i * 2 + 2], 16).unwrap();
    }
    let mut web = host.connect().await;
    web.send(&ClientMessage::Auth(AuthRequest::pairing_token(
        hello("web-restart-test"),
        None,
        &token,
    )))
    .await
    .unwrap();
    let ServerMessage::Accepted(mut paired) = receive(&mut web).await else {
        panic!("pair")
    };
    let mut issued = paired
        .credential
        .take()
        .expect("pairing issues a credential");
    let credential = issued.credential_id().unwrap();
    let secret = zeroize::Zeroizing::new(issued.take_secret().unwrap());
    drop(web);
    drop(owner);
    drop(host);

    let host = ManagedHost::start(root.path(), state.path());
    let mut web = host.connect().await;
    web.send(&ClientMessage::Auth(AuthRequest::device_token(
        hello("web-restart-test"),
        None,
        &credential,
        &secret,
    )))
    .await
    .unwrap();
    assert!(matches!(
        receive(&mut web).await,
        ServerMessage::Accepted(_)
    ));
    let mut owner = host.owner().await;
    let ResponseBody::HostDeviceList(list) = request(
        &mut owner,
        "devices",
        RequestBody::HostDeviceList(HostDeviceListRequest {}),
    )
    .await
    else {
        panic!("devices")
    };
    let device = list
        .devices
        .iter()
        .find(|device| device.client_id == "web-restart-test")
        .unwrap();
    assert!(matches!(
        request(
            &mut owner,
            "revoke",
            RequestBody::HostDeviceRevoke(HostDeviceRevokeRequest {
                device_id: device.id.clone()
            })
        )
        .await,
        ResponseBody::HostDeviceRevoke(HostDeviceRevokeResponse { revoked: true })
    ));
    drop(web);
    drop(owner);
    drop(host);

    let host = ManagedHost::start(root.path(), state.path());
    let mut web = host.connect().await;
    web.send(&ClientMessage::Auth(AuthRequest::device_token(
        hello("web-restart-test"),
        None,
        &credential,
        &secret,
    )))
    .await
    .unwrap();
    assert!(matches!(receive(&mut web).await, ServerMessage::Error(_)));
    let mut owner = host.owner().await;
    let ResponseBody::HostInvite(invite) = request(
        &mut owner,
        "reinvite",
        RequestBody::HostInvite(HostInviteRequest::default()),
    )
    .await
    else {
        panic!("reinvite")
    };
    let fragment = InviteFragment::parse(&invite.url).expect("invite url");
    let mut token = zeroize::Zeroizing::new([0u8; 32]);
    for (i, byte) in token.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&fragment.token()[i * 2..i * 2 + 2], 16).unwrap();
    }
    let mut replacement = host.connect().await;
    replacement
        .send(&ClientMessage::Auth(AuthRequest::pairing_token(
            hello("web-new-device"),
            None,
            &token,
        )))
        .await
        .unwrap();
    assert!(matches!(
        receive(&mut replacement).await,
        ServerMessage::Accepted(_)
    ));
}
