//! QUIC（UDP）と WebSocket（TCP）を同じアドレスで待ち受ける処理の実接続検証。
//!
//! `port 0` の自動割当と、固定 port が TCP で埋まっている場合を確認する。

mod common;

use std::{net::SocketAddr, sync::OnceLock, time::Duration};

use tokio::sync::{Mutex, MutexGuard};

use common::live_setup;
use sf_host_remote::*;

const TIMEOUT: Duration = Duration::from_secs(10);

/// この binary の live 検証を直列化する。
///
/// どちらも実 port を待ち受け、うち 1 本は「特定の port が空く」ことを確かめる。
/// 並行に走らせると、片方が握っている port を他方が「まだ空かない」と見てしまい、
/// 解放の遅れと区別できない。port を跨いだ排他は OS に任せ、ここでは test 間だけ直列化する。
async fn exclusive() -> MutexGuard<'static, ()> {
    static GUARD: OnceLock<Mutex<()>> = OnceLock::new();
    GUARD.get_or_init(|| Mutex::new(())).lock().await
}

/// 自動割当でも TCP 側が同じ番号で待ち受け、ブラウザーから到達できる。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_auto_assigned_port_serves_both_protocols() {
    let _exclusive = exclusive().await;
    let live = live_setup();
    let servers = RemoteServers::bind(
        "127.0.0.1:0".parse().unwrap(),
        live.tls.clone(),
        live.auth.clone(),
        live.handler.clone(),
        RemoteLimits::default(),
    )
    .await
    .unwrap();
    let address = servers.listening_address().unwrap();
    // QUIC が選んだ番号の TCP が待ち受けている。upgrade はせず到達性だけを見る。
    tokio::time::timeout(TIMEOUT, tokio::net::TcpStream::connect(address))
        .await
        .expect("WebSocket の待ち受けが応答しない")
        .expect("WebSocket の待ち受けへ接続できない");
    servers.shutdown().await;
}

/// 固定 port が TCP で埋まっていれば、黙って別の番号へ移らずに失敗する。
/// 失敗した試行の QUIC は解放され、同じ番号をもう一度使える。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_explicit_port_taken_by_tcp_fails_and_releases_quic() {
    let _exclusive = exclusive().await;
    let live = live_setup();
    let blocker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = blocker.local_addr().unwrap();
    let result = RemoteServers::bind(
        address,
        live.tls.clone(),
        live.auth.clone(),
        live.handler.clone(),
        RemoteLimits::default(),
    )
    .await;
    assert!(
        result.is_err(),
        "TCP が埋まっている固定 port で待ち受けを始めてはいけない"
    );
    wait_until_udp_is_free(address).await;
}

/// 解放は非同期に進むため、番号が空くまで短時間だけ待つ。
async fn wait_until_udp_is_free(address: SocketAddr) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let error = match std::net::UdpSocket::bind(address) {
            Ok(_) => return,
            Err(error) => error,
        };
        assert!(
            tokio::time::Instant::now() < deadline,
            "失敗した試行の QUIC が解放されていない: {address} ({error:?})"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
