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
