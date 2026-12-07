//! NIC のアドレスから、招待に載せられる接続先を選ぶ判断。
//!
//! Host は候補の並び順を、Client は表示種別を必要とする。どちらも同じ基準
//! （loopback / リンクローカルは候補にしない、Tailscale は先頭）を使うため、
//! 判断をここ 1 箇所に置く。

use std::net::Ipv4Addr;

/// 招待の接続先として案内できる IPv4 か。
pub fn is_advertisable(ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()
}

/// Tailscale の CGNAT 範囲（100.64.0.0/10）か、名前が Tailscale の NIC か。
pub fn is_tailscale_interface(interface: &str, ip: Ipv4Addr) -> bool {
    interface.to_ascii_lowercase().contains("tailscale")
        || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]))
}

/// OS が持つアダプターの IPv4 アドレスを、アダプター名と一緒に列挙する。
///
/// Windows では `sysinfo` が MAC アドレスを持たない仮想アダプターを除くため、
/// Tailscale の Wintun アダプターごと落ちる。招待の接続先には Tailscale が要るので、
/// Windows は OS のアダプター一覧をそのまま読む。
///
/// Windows 以外は空を返す。呼び出し側が `sysinfo` で列挙する（そちらは仮想 NIC も
/// そのまま返すため、この回避は要らない）。
pub fn enumerable_interfaces() -> Vec<(String, Ipv4Addr)> {
    #[cfg(windows)]
    {
        windows::adapter_addresses()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
mod windows {
    use std::{net::Ipv4Addr, ptr};

    use windows_sys::Win32::{
        NetworkManagement::IpHelper::{
            GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
            GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
        },
        Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN},
    };

    /// 推奨される初期バッファー。足りなければ OS が要求量を返す。
    const INITIAL_BUFFER: u32 = 15 * 1024;
    const ERROR_SUCCESS: u32 = 0;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;

    /// すべてのアダプターの IPv4 ユニキャストアドレスを返す。
    ///
    /// 状態や MAC の有無では絞らない。仮想アダプターこそ招待に使いたい接続先であり、
    /// 絞ると Tailscale が消える。案内してよいかの判断は [`is_advertisable`] が行う。
    pub(super) fn adapter_addresses() -> Vec<(String, Ipv4Addr)> {
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut size = INITIAL_BUFFER;
        let mut buffer = vec![0u8; size as usize];
        loop {
            let result = unsafe {
                GetAdaptersAddresses(
                    AF_UNSPEC as u32,
                    flags,
                    ptr::null_mut(),
                    buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>(),
                    &mut size,
                )
            };
            if result == ERROR_BUFFER_OVERFLOW {
                buffer.resize(size as usize, 0);
                continue;
            }
            if result != ERROR_SUCCESS {
                return Vec::new();
            }
            break;
        }
        let mut addresses = Vec::new();
        let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while let Some(current) = unsafe { adapter.as_ref() } {
            let name = unsafe { wide_to_string(current.FriendlyName) };
            let mut unicast = current.FirstUnicastAddress;
            while let Some(entry) = unsafe { unicast.as_ref() } {
                if let Some(socket) = unsafe { entry.Address.lpSockaddr.as_ref() }
                    && socket.sa_family == AF_INET as u16
                {
                    let v4 = unsafe { &*(socket as *const _ as *const SOCKADDR_IN) };
                    // S_addr は network byte order。バイト列として読めばそのまま IPv4 になる。
                    let ip = Ipv4Addr::from(unsafe { v4.sin_addr.S_un.S_addr }.to_ne_bytes());
                    addresses.push((name.clone(), ip));
                }
                unicast = entry.Next;
            }
            adapter = current.Next;
        }
        addresses
    }

    /// NUL 終端の UTF-16 を文字列へ写す。名前は並び順にだけ使うため、壊れても空にする。
    unsafe fn wide_to_string(value: *const u16) -> String {
        if value.is_null() {
            return String::new();
        }
        let mut length = 0usize;
        while unsafe { *value.add(length) } != 0 {
            length += 1;
        }
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(value, length) })
    }
}

/// 案内できるアドレスだけを、推奨順に並べて返す。
///
/// Tailscale を先頭にし、次に NIC 名で安定させ、同じ IP は 1 つに畳む。
pub fn ordered_addresses(interfaces: Vec<(String, Ipv4Addr)>) -> Vec<(String, Ipv4Addr)> {
    let mut addresses = interfaces
        .into_iter()
        .filter(|(_, ip)| is_advertisable(*ip))
        .collect::<Vec<_>>();
    addresses.sort_by_key(|(name, ip)| {
        (
            !is_tailscale_interface(name, *ip),
            name.to_ascii_lowercase(),
            *ip,
        )
    });
    addresses.dedup_by_key(|(_, ip)| *ip);
    addresses
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailscale_comes_first_and_duplicates_collapse() {
        let interfaces = vec![
            ("wlan0".to_owned(), Ipv4Addr::new(192, 168, 1, 5)),
            ("tailscale0".to_owned(), Ipv4Addr::new(100, 64, 1, 2)),
            ("eth0".to_owned(), Ipv4Addr::new(192, 168, 1, 5)),
            ("lo".to_owned(), Ipv4Addr::new(127, 0, 0, 1)),
        ];
        let ordered = ordered_addresses(interfaces);
        assert_eq!(ordered[0].1, Ipv4Addr::new(100, 64, 1, 2));
        assert_eq!(ordered.len(), 2, "loopback は落とし、同じ IP は畳む");
    }

    #[test]
    fn cgnat_range_counts_as_tailscale_without_the_name() {
        assert!(is_tailscale_interface(
            "eth0",
            Ipv4Addr::new(100, 100, 1, 2)
        ));
        assert!(!is_tailscale_interface(
            "eth0",
            Ipv4Addr::new(192, 168, 1, 2)
        ));
    }
}
