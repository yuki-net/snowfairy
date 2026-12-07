//! 招待の発行に合わせて開く、loopback 以外の待受。
//!
//! 製品起動の Host は常時 loopback だけで待つ。他の端末へ渡す招待を発行したときだけ
//! 別インスタンスで外部待受を開き、token の期限または使用後に閉じる。閉じるのは、その
//! 待受経由の接続が無いときだけにする（接続中の Session を切らない）。

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use host_remote::{
    RemoteLimits, RemoteRequestHandler, RemoteResponseFuture, RemoteServers,
    RemoteSubscriptionFuture, SessionGrant, SharedRemoteAuth, Tls13ServerConfig,
};
use protocol_wire::RequestEnvelope;
use tokio::sync::Mutex as AsyncMutex;

use crate::InvitationMaterial;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// 外部待受を閉じてよいかを確かめる間隔。
///
/// 閉じるのを遅らせてよい側に倒し、接続中の Session を切らないことを優先する。
const WATCH_INTERVAL: Duration = Duration::from_millis(500);

/// 候補の一覧だけを求められて開いた待受を、閉じるまでの猶予。
///
/// 招待を発行すれば token の期限で延びる。一覧を見ただけで外部待受を開いたままにしない。
const OPEN_LIFETIME: Duration = Duration::from_secs(300);

/// 招待の発行中だけ開く待受。
pub struct InviteListener {
    shared: Arc<Shared>,
    tls: Tls13ServerConfig,
    auth: SharedRemoteAuth,
    limits: RemoteLimits,
    /// 開く順序を直列化する。二重に bind して稼働中の待受を置き換えない。
    opening: AsyncMutex<()>,
    /// 外部待受へ渡す handler。handler 自身がこの型を保持するため、生成後に埋める。
    handler: OnceLock<Arc<dyn RemoteRequestHandler>>,
}

struct Shared {
    invitation: Arc<InvitationMaterial>,
    runtime: tokio::runtime::Handle,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    servers: Option<RemoteServers>,
    watch: Option<Arc<SessionWatch>>,
    /// 閉じてよくなる時刻。未設定なら期限を見ない。
    deadline: Option<Instant>,
    /// 監視 task の世代。開き直したときに古い監視を無効にする。
    generation: u64,
}

impl InviteListener {
    /// Tokio の runtime 上で作る。停止の監視はこの runtime へ spawn する。
    pub fn new(
        tls: Tls13ServerConfig,
        auth: SharedRemoteAuth,
        limits: RemoteLimits,
        invitation: Arc<InvitationMaterial>,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                invitation,
                runtime: tokio::runtime::Handle::current(),
                state: Mutex::new(State::default()),
            }),
            tls,
            auth,
            limits,
            opening: AsyncMutex::new(()),
            handler: OnceLock::new(),
        }
    }

    /// 外部待受へ渡す handler を結び付ける。
    ///
    /// 待受は loopback と同じ handler を使う。`HostRemoteHandler` がこの型を保持するため、
    /// 生成後に 1 度だけ呼ぶ。
    pub fn attach(&self, handler: Arc<dyn RemoteRequestHandler>) {
        let _ = self.handler.set(handler);
    }

    /// 外部からの接続を受け付け、案内する候補を公開する。開いていれば何もしない。
    ///
    /// ポートは loopback とは別に選ぶ。同じ証明書・認証・handler を使う。
    pub async fn open(&self) -> Result<(), Error> {
        let _opening = self.opening.lock().await;
        if self.shared.lock().servers.is_some() {
            return Ok(());
        }
        let Some(handler) = self.handler.get().cloned() else {
            return Err("外部待受の handler が未設定です".into());
        };
        let watch = Arc::new(SessionWatch::new(handler));
        let watched: Arc<dyn RemoteRequestHandler> = watch.clone();
        let servers = RemoteServers::bind(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
            self.tls.clone(),
            self.auth.clone(),
            watched,
            self.limits,
        )
        .await?;
        let port = servers.listening_address()?.port();
        let mut state = self.shared.lock();
        state.generation = state.generation.wrapping_add(1);
        // 招待を発行しなくても、猶予を過ぎれば閉じる。
        state.deadline = Some(Instant::now() + OPEN_LIFETIME);
        state.watch = Some(watch);
        state.servers = Some(servers);
        // 候補は待受の確定後に作る。bind アドレスは載せず、NIC の非 loopback を推奨順に並べる。
        self.shared
            .invitation
            .publish_invite(invite_addresses(port, local_interfaces()));
        let generation = state.generation;
        drop(state);
        self.shared.spawn_watch(generation);
        Ok(())
    }

    /// token の期限を待受の寿命として反映する。再発行では期限を延ばす。
    pub fn arm_until(&self, expires_at: u64) {
        let mut state = self.shared.lock();
        state.deadline = Some(deadline_at(expires_at));
        if let Some(watch) = &state.watch {
            // 新しい token の期限で待つため、前の token で使われた印は戻す。
            watch.reset_used();
        }
    }

    /// 案内を取り下げ、待受を閉じてよい状態にする。
    ///
    /// 接続中の Session があれば、閉じるのは監視に任せる（接続を切らない）。
    pub fn withdraw(&self) {
        let mut state = self.shared.lock();
        self.shared.invitation.withdraw_invite();
        if state.servers.is_some() {
            state.deadline = Some(Instant::now());
        }
    }

    /// 外部待受の待ち受けアドレス。閉じている間は `None`。
    pub fn listening_address(&self) -> Option<SocketAddr> {
        let state = self.shared.lock();
        state
            .servers
            .as_ref()
            .and_then(|servers| servers.listening_address().ok())
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // 待受の状態を壊す panic を想定しない。panic しても閉じる判断は続けられる。
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn spawn_watch(self: &Arc<Self>, generation: u64) {
        let shared = Arc::clone(self);
        self.runtime
            .spawn(async move { watch_closing(shared, generation).await });
    }
}

/// 閉じてよくなるまで待ち、条件を満たしたら待受を止める。
async fn watch_closing(shared: Arc<Shared>, generation: u64) {
    loop {
        tokio::time::sleep(WATCH_INTERVAL).await;
        let closing = {
            let mut state = shared.lock();
            if state.generation != generation {
                return;
            }
            let Some(servers) = state.servers.as_ref() else {
                return;
            };
            let active = servers.active_connections();
            let used = state.watch.as_ref().is_some_and(|watch| watch.used());
            if !should_close(active, used, state.deadline, Instant::now()) {
                continue;
            }
            let servers = state.servers.take();
            // 閉じる途中の待受を案内しないよう、候補を先に取り下げる。
            shared.invitation.withdraw_invite();
            state.watch = None;
            state.deadline = None;
            servers
        };
        let Some(servers) = closing else { continue };
        // 接続が無いことを確かめてから停止する。判断と停止の間に届いた接続は切れるが、
        // 期限切れか使用済みの待受なので、招待を再発行すれば開き直せる。
        servers.shutdown().await;
        return;
    }
}

/// 待受を閉じてよいか。期限切れか使用済みで、この待受経由の接続が無いときだけ閉じる。
fn should_close(active: usize, used: bool, deadline: Option<Instant>, now: Instant) -> bool {
    active == 0 && (used || deadline.is_some_and(|deadline| now >= deadline))
}

/// unix 秒の期限を、待受の寿命に使う単調時刻へ写す。過ぎていれば今。
fn deadline_at(expires_at: u64) -> Instant {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    Instant::now() + Duration::from_secs(expires_at.saturating_sub(now))
}

/// 招待に載せる候補を、外部待受のポートと NIC から推奨順に作る。
fn invite_addresses(port: u16, interfaces: Vec<(String, Ipv4Addr)>) -> Vec<SocketAddr> {
    protocol_types::network::ordered_addresses(interfaces)
        .into_iter()
        .map(|(_, ip)| SocketAddr::new(IpAddr::V4(ip), port))
        .collect()
}

/// 同じ PC の LAN / Tailscale アドレスを列挙する。
///
/// Windows の `sysinfo` は MAC アドレスを持たない仮想 NIC を除くため、Tailscale の
/// アダプターが落ちる。OS の一覧が取れたらそちらを使い、取れない環境だけ `sysinfo` に任せる。
pub fn local_interfaces() -> Vec<(String, Ipv4Addr)> {
    let interfaces = protocol_types::network::enumerable_interfaces();
    let interfaces = if interfaces.is_empty() {
        sysinfo::Networks::new_with_refreshed_list()
            .list()
            .iter()
            .flat_map(|(name, network)| {
                network
                    .ip_networks()
                    .iter()
                    .map(move |address| (name.clone(), address.addr))
            })
            .filter_map(|(name, address)| {
                let IpAddr::V4(ip) = address else {
                    return None;
                };
                Some((name, ip))
            })
            .collect()
    } else {
        interfaces
    };
    interfaces
        .into_iter()
        .filter(|(_, ip)| protocol_types::network::is_advertisable(*ip))
        .collect()
}

/// この待受経由で認証済みの Session が付いたかを覚える。
///
/// 接続本数は transport が数えるが、認証前に落ちた接続（port 走査など）と区別できない。
/// 招待が使われたかは Session が付いたかで判断する。
struct SessionWatch {
    inner: Arc<dyn RemoteRequestHandler>,
    used: AtomicBool,
}

impl SessionWatch {
    fn new(inner: Arc<dyn RemoteRequestHandler>) -> Self {
        Self {
            inner,
            used: AtomicBool::new(false),
        }
    }

    fn used(&self) -> bool {
        self.used.load(Ordering::Relaxed)
    }

    fn reset_used(&self) {
        self.used.store(false, Ordering::Relaxed);
    }

    fn observe(&self) {
        self.used.store(true, Ordering::Relaxed);
    }
}

impl RemoteRequestHandler for SessionWatch {
    fn handle(&self, session: SessionGrant, request: RequestEnvelope) -> RemoteResponseFuture<'_> {
        self.observe();
        self.inner.handle(session, request)
    }

    fn subscribe(&self, session: SessionGrant) -> RemoteSubscriptionFuture<'_> {
        self.observe();
        self.inner.subscribe(session)
    }

    fn disconnect(&self, session: &SessionGrant) {
        self.inner.disconnect(session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interfaces() -> Vec<(String, Ipv4Addr)> {
        vec![
            ("Ethernet".to_owned(), Ipv4Addr::new(192, 168, 1, 5)),
            ("Tailscale".to_owned(), Ipv4Addr::new(100, 64, 1, 23)),
        ]
    }

    /// 候補は外部待受のポートを使い、bind アドレス（wildcard）と loopback を載せない。
    #[test]
    fn candidates_use_the_external_port_and_skip_the_bind_address() {
        let mut interfaces = interfaces();
        interfaces.push(("Loopback".to_owned(), Ipv4Addr::LOCALHOST));
        assert_eq!(
            invite_addresses(4788, interfaces),
            [
                "100.64.1.23:4788".parse::<SocketAddr>().unwrap(),
                "192.168.1.5:4788".parse::<SocketAddr>().unwrap(),
            ]
        );
        // NIC が無ければ候補も無い。wildcard を案内しない。
        assert!(invite_addresses(4788, Vec::new()).is_empty());
    }

    /// 期限切れか使用済みでも、その待受経由の接続が残っている間は閉じない。
    #[test]
    fn a_listener_with_a_connection_is_not_closed() {
        let now = Instant::now();
        let past = now - Duration::from_secs(1);
        let future = now + Duration::from_secs(60);
        assert!(!should_close(1, true, Some(past), now));
        assert!(!should_close(2, false, Some(past), now));
        assert!(should_close(0, true, Some(past), now));
        assert!(should_close(0, false, Some(past), now));
        // 期限内で未使用なら開いたままにする。
        assert!(!should_close(0, false, Some(future), now));
        // 使用後は期限を待たない。
        assert!(should_close(0, true, Some(future), now));
        // 発行前（期限未設定・未使用）は閉じない。
        assert!(!should_close(0, false, None, now));
    }

    #[test]
    fn an_expired_deadline_is_now() {
        let expired = deadline_at(0);
        assert!(expired <= Instant::now());
        let future = deadline_at(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
                + 300,
        );
        assert!(future > Instant::now() + Duration::from_secs(240));
    }
}
