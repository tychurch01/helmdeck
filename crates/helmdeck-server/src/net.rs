//! Pick the address a phone on the home Wi-Fi should use (skipping VPN/virtual adapters).
use std::net::{IpAddr, Ipv4Addr};

const VIRTUAL: [&str; 7] = ["vethernet", "virtualbox", "vmware", "loopback", "docker", "wsl", "hyper-v"];

fn rank(ip: Ipv4Addr) -> Option<u8> {
    let o = ip.octets();
    match o {
        [192, 168, ..] => Some(0),
        [172, b, ..] if (16..=31).contains(&b) => Some(1),
        [10, ..] => Some(2),
        _ => None, // public, loopback, CGNAT (100.64/10, e.g. Tailscale), link-local
    }
}

/// Private IPv4 addresses from `ifaces`, most likely home-LAN first.
pub fn pick_lan_addrs(ifaces: &[(String, IpAddr)]) -> Vec<(String, Ipv4Addr)> {
    let mut out: Vec<(u8, String, Ipv4Addr)> = ifaces
        .iter()
        .filter_map(|(name, ip)| match ip {
            IpAddr::V4(v4) => Some((name, *v4)),
            IpAddr::V6(_) => None,
        })
        .filter(|(name, _)| {
            let n = name.to_ascii_lowercase();
            !VIRTUAL.iter().any(|v| n.contains(v))
        })
        .filter_map(|(name, ip)| rank(ip).map(|r| (r, name.clone(), ip)))
        .collect();
    out.sort_by_key(|(r, _, _)| *r);
    out.dedup_by(|a, b| a.2 == b.2);
    out.into_iter().map(|(_, n, ip)| (n, ip)).collect()
}

/// This PC's candidate LAN addresses.
pub fn lan_addrs() -> Vec<(String, Ipv4Addr)> {
    let ifaces = local_ip_address::list_afinet_netifas().unwrap_or_default();
    pick_lan_addrs(&ifaces)
}
