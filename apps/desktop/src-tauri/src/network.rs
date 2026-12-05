//! The addresses other devices on the network can use to reach this one.

use std::net::{IpAddr, SocketAddr, UdpSocket};

/// LAN addresses of this device, the one most likely to work first.
pub fn reachable_addresses() -> Vec<IpAddr> {
    let mut addresses: Vec<IpAddr> = Vec::new();
    let found = if_addrs::get_if_addrs().unwrap_or_default();
    for ip in found.iter().map(|interface| interface.ip()) {
        if is_reachable(&ip) && !addresses.contains(&ip) {
            addresses.push(ip);
        }
    }
    let primary = primary_address();
    addresses.sort_by_key(|ip| (Some(*ip) != primary, ip.is_ipv6()));
    addresses
}

fn is_reachable(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified(),
        IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified() && !v6.is_unicast_link_local(),
    }
}

/// The address of the interface the system would use for outgoing traffic.
fn primary_address() -> Option<IpAddr> {
    // Connecting a UDP socket sends nothing; it only asks the OS which interface it would use.
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let address: SocketAddr = socket.local_addr().ok()?;
    (!address.ip().is_unspecified()).then(|| address.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_and_link_local_are_not_reachable() {
        assert!(!is_reachable(&"127.0.0.1".parse().unwrap()));
        assert!(!is_reachable(&"169.254.10.2".parse().unwrap()));
        assert!(!is_reachable(&"fe80::1".parse().unwrap()));
        assert!(is_reachable(&"192.168.1.24".parse().unwrap()));
    }
}
