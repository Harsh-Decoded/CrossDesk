use std::net::{IpAddr, SocketAddr};

use cdrp_application::ports::TransportError;

/// Turns what a person typed into a socket address.
///
/// Accepts `host`, `host:port`, `[ipv6]:port` and a bare IPv6 address.
pub async fn resolve_address(input: &str, default_port: u16) -> Result<SocketAddr, TransportError> {
    let address = input.trim();
    if let Ok(socket) = address.parse::<SocketAddr>() {
        return Ok(socket);
    }
    if let Ok(ip) = address.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, default_port));
    }
    let with_port = if address.contains(':') {
        address.to_owned()
    } else {
        format!("{address}:{default_port}")
    };
    tokio::net::lookup_host(with_port)
        .await
        .ok()
        .and_then(|mut found| found.next())
        .ok_or_else(|| TransportError::Connect(format!("Cannot find a device at \"{address}\".")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn resolves_common_address_forms() {
        let parsed = |s: &str| s.parse::<SocketAddr>().unwrap();
        assert_eq!(
            resolve_address("192.168.1.5", 46464).await.unwrap(),
            parsed("192.168.1.5:46464")
        );
        assert_eq!(
            resolve_address(" 10.0.0.2:5000 ", 1).await.unwrap(),
            parsed("10.0.0.2:5000")
        );
        assert_eq!(
            resolve_address("fe80::1", 46464).await.unwrap(),
            parsed("[fe80::1]:46464")
        );
        assert!(resolve_address("localhost", 46464).await.is_ok());
        assert!(
            resolve_address("no-such-host.invalid", 46464)
                .await
                .is_err()
        );
    }
}
