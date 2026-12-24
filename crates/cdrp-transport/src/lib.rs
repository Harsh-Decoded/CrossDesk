//! QUIC adapter for the CrossDesk transport ports.
//!
//! * [`QuicListener`] — host side, implements [`Listener`].
//! * [`QuicDialer`] — viewer side, implements [`Dialer`].
//! * Both use mutual TLS 1.3 with each device's own key (see `tls`).

mod address;
mod connection;
mod handshakes;
mod tls;

use std::net::{Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::ports::{Dialer, Listener, PeerConnection, TransportError};
use cdrp_security::DeviceIdentity;
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::sync::Mutex;

pub use address::resolve_addresses;
pub use connection::QuicConnection;

use crate::handshakes::Handshakes;

const SERVER_NAME: &str = "crossdesk.device";
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const KEEP_ALIVE: Duration = Duration::from_secs(5);
const LAST_PACKETS_TIME: Duration = Duration::from_millis(150);
const MAX_STREAMS: u32 = 16;
/// What one stream can hold before anybody reads it: 100 Mbit/s at 100 ms to the other device. This
/// is also what quinn takes if nobody says anything.
const UNREAD_LIMIT: u32 = 1_250_000;

fn transport_config() -> Result<Arc<quinn::TransportConfig>, TransportError> {
    let mut config = quinn::TransportConfig::default();
    let idle = quinn::IdleTimeout::try_from(IDLE_TIMEOUT)
        .map_err(|error| TransportError::Other(error.to_string()))?;
    config
        .max_idle_timeout(Some(idle))
        .keep_alive_interval(Some(KEEP_ALIVE))
        .stream_receive_window(UNREAD_LIMIT.into())
        .max_concurrent_bidi_streams(MAX_STREAMS.into())
        .max_concurrent_uni_streams(MAX_STREAMS.into());
    Ok(Arc::new(config))
}

fn other(error: impl std::fmt::Display) -> TransportError {
    TransportError::Other(error.to_string())
}

/// A UDP socket on all interfaces that accepts both IPv4 and IPv6. Windows makes IPv6
/// sockets IPv6-only by default, so dual-stack is switched on explicitly. Falls back to
/// IPv4 only on machines without IPv6.
///
/// Not when the port is taken: Windows would give the IPv4 half of it away a second time.
fn all_interfaces_socket(port: u16) -> std::io::Result<UdpSocket> {
    let dual_stack = || -> std::io::Result<UdpSocket> {
        let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_only_v6(false)?;
        socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
        Ok(socket.into())
    };
    match dual_stack() {
        Err(error) if is_taken(&error) => Err(error),
        Err(_) => UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], port))),
        socket => socket,
    }
}

fn is_taken(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{AddrInUse, PermissionDenied};
    // Windows says the second one when the other program wants the port for itself alone.
    matches!(error.kind(), AddrInUse | PermissionDenied)
}

fn endpoint_on_all_interfaces(
    server: Option<quinn::ServerConfig>,
    port: u16,
) -> Result<quinn::Endpoint, TransportError> {
    let socket = all_interfaces_socket(port).map_err(other)?;
    let runtime = quinn::default_runtime().ok_or_else(|| other("no async runtime"))?;
    quinn::Endpoint::new(quinn::EndpointConfig::default(), server, socket, runtime).map_err(other)
}

/// Accepts viewer connections on a UDP port.
#[derive(Debug)]
pub struct QuicListener {
    endpoint: quinn::Endpoint,
    handshakes: Mutex<Handshakes>,
}

impl QuicListener {
    /// Binds to all interfaces, IPv4 and IPv6.
    pub fn bind(identity: &DeviceIdentity, port: u16) -> Result<Self, TransportError> {
        let endpoint = endpoint_on_all_interfaces(Some(server_config(identity)?), port)?;
        Ok(Self::on(endpoint))
    }

    /// Binds to one address only (used by tests).
    pub fn bind_to(identity: &DeviceIdentity, address: SocketAddr) -> Result<Self, TransportError> {
        let endpoint = quinn::Endpoint::server(server_config(identity)?, address).map_err(other)?;
        Ok(Self::on(endpoint))
    }

    fn on(endpoint: quinn::Endpoint) -> Self {
        Self {
            endpoint,
            handshakes: Mutex::default(),
        }
    }
}

fn server_config(identity: &DeviceIdentity) -> Result<quinn::ServerConfig, TransportError> {
    let tls = tls::server_config(identity).map_err(other)?;
    let crypto = QuicServerConfig::try_from(tls).map_err(other)?;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    config.transport_config(transport_config()?);
    Ok(config)
}

#[async_trait]
impl Listener for QuicListener {
    async fn accept(&self) -> Option<Result<Arc<dyn PeerConnection>, TransportError>> {
        let mut handshakes = self.handshakes.lock().await;
        loop {
            tokio::select! {
                Some(finished) = handshakes.next() => {
                    return Some(finished.map(|connection| Arc::new(connection) as _));
                }
                incoming = self.endpoint.accept() => handshakes.start(incoming?),
            }
        }
    }

    fn local_address(&self) -> Result<SocketAddr, TransportError> {
        self.endpoint.local_addr().map_err(other)
    }

    async fn shutdown(&self) {
        self.endpoint.close(0u32.into(), b"shutdown");
        send_last_packets(&self.endpoint).await;
    }
}

/// A task of its own sends the last packets. If the program ends before that, the others wait for
/// an answer until they give up.
async fn send_last_packets(endpoint: &quinn::Endpoint) {
    let _ = tokio::time::timeout(LAST_PACKETS_TIME, endpoint.wait_idle()).await;
}

/// Opens connections to hosts.
#[derive(Debug)]
pub struct QuicDialer {
    endpoint: quinn::Endpoint,
}

impl QuicDialer {
    pub fn new(identity: &DeviceIdentity) -> Result<Self, TransportError> {
        let tls = tls::client_config(identity).map_err(other)?;
        let crypto = QuicClientConfig::try_from(tls).map_err(other)?;
        let mut config = quinn::ClientConfig::new(Arc::new(crypto));
        config.transport_config(transport_config()?);

        let mut endpoint = endpoint_on_all_interfaces(None, 0)?;
        endpoint.set_default_client_config(config);
        Ok(Self { endpoint })
    }

    async fn connect(&self, address: SocketAddr) -> Result<QuicConnection, TransportError> {
        let connecting = self
            .endpoint
            .connect(address, SERVER_NAME)
            .map_err(|error| TransportError::Connect(error.to_string()))?;
        let connection = connecting.await.map_err(connection::dial_error)?;
        QuicConnection::new(connection)
    }
}

#[async_trait]
impl Dialer for QuicDialer {
    async fn dial(&self, address: SocketAddr) -> Result<Arc<dyn PeerConnection>, TransportError> {
        Ok(Arc::new(self.connect(address).await?))
    }

    async fn flush_closed(&self) {
        send_last_packets(&self.endpoint).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Much shorter than [`IDLE_TIMEOUT`].
    const SOON: Duration = Duration::from_secs(5);

    #[tokio::test(flavor = "multi_thread")]
    async fn whoever_is_cut_off_by_a_program_that_ends_knows_it_soon() {
        let any_port = "127.0.0.1:0".parse().unwrap();
        let (tell_address, address) = tokio::sync::oneshot::channel();
        let program = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async {
                let identity = DeviceIdentity::generate().unwrap();
                let listener = QuicListener::bind_to(&identity, any_port).unwrap();
                tell_address
                    .send(listener.local_address().unwrap())
                    .unwrap();
                let _visitor = listener.accept().await.unwrap().unwrap();
                listener.shutdown().await;
            });
        });

        let dialer = QuicDialer::new(&DeviceIdentity::generate().unwrap()).unwrap();
        let connection = dialer.dial(address.await.unwrap()).await.unwrap();
        let told = tokio::time::timeout(SOON, connection.closed()).await;
        assert!(told.is_ok(), "nobody told the visitor");
        program.join().unwrap();
    }
}
