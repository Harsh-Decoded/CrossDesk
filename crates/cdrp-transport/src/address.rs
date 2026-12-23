use std::net::{IpAddr, SocketAddr};

/// Turns what a person typed into the addresses that it can mean, the best one first. There is none
/// if nobody has this name.
///
/// Accepts `host`, `host:port`, `[ipv6]:port` and a bare IPv6 address. A host name often has an IPv6
/// address and an IPv4 one.
pub async fn resolve_addresses(input: &str, default_port: u16) -> Vec<SocketAddr> {
    let address = input.trim();
    if let Ok(socket) = address.parse::<SocketAddr>() {
        return vec![socket];
    }
    if let Ok(ip) = address.parse::<IpAddr>() {
        return vec![SocketAddr::new(ip, default_port)];
    }
    let with_port = if address.contains(':') {
        address.to_owned()
    } else {
        format!("{address}:{default_port}")
    };
    let found = tokio::net::lookup_host(with_port).await;
    found.map(Iterator::collect).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn resolves_common_address_forms() {
        for (typed, default_port, meant) in [
            ("192.168.1.5", 46464, "192.168.1.5:46464"),
            (" 10.0.0.2:5000 ", 1, "10.0.0.2:5000"),
            ("fe80::1", 46464, "[fe80::1]:46464"),
        ] {
            let meant: SocketAddr = meant.parse().unwrap();
            assert_eq!(resolve_addresses(typed, default_port).await, [meant]);
        }
        let here = resolve_addresses("localhost", 46464).await;
        assert!(here.contains(&([127, 0, 0, 1], 46464).into()), "{here:?}");
        let nowhere = resolve_addresses("no-such-host.invalid", 46464).await;
        assert!(nowhere.is_empty());
    }
}
