use helmdeck_server::net::pick_lan_addrs;
use std::net::{IpAddr, Ipv4Addr};

fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(a, b, c, d))
}

#[test]
fn prefers_home_wifi_over_vpn_and_virtual_adapters() {
    let ifaces = vec![
        ("Tailscale".to_string(), v4(100, 101, 1, 2)),
        ("ProtonVPN".to_string(), v4(10, 2, 0, 2)),
        ("vEthernet (WSL)".to_string(), v4(172, 20, 0, 1)),
        ("Loopback Pseudo-Interface 1".to_string(), v4(127, 0, 0, 1)),
        ("Wi-Fi".to_string(), v4(192, 168, 1, 20)),
        ("Ethernet".to_string(), "fe80::1".parse().unwrap()),
    ];
    let picked = pick_lan_addrs(&ifaces);
    assert_eq!(picked[0], ("Wi-Fi".to_string(), Ipv4Addr::new(192, 168, 1, 20)));
    // CGNAT (Tailscale), loopback, IPv6, and Hyper-V/WSL adapters are dropped
    assert!(picked.iter().all(|(_, ip)| ip.octets()[0] != 100 && !ip.is_loopback()));
    assert!(picked.iter().all(|(n, _)| !n.starts_with("vEthernet")));
    // the 10.x VPN address is still listed, just not first
    assert!(picked.iter().any(|(_, ip)| *ip == Ipv4Addr::new(10, 2, 0, 2)));
}

#[test]
fn empty_when_no_private_ipv4() {
    assert!(pick_lan_addrs(&[("Loopback".into(), v4(127, 0, 0, 1))]).is_empty());
}
