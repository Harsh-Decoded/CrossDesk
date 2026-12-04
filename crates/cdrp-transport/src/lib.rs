//! QUIC adapter for the CrossDesk transport ports.
//!
//! * [`QuicListener`] — host side, implements [`Listener`].
//! * [`QuicDialer`] — viewer side, implements [`Dialer`].
//! * Both use mutual TLS 1.3 with each device's own key (see `tls`).

mod address;
mod connection;
mod tls;

use std::net::{Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::ports::{Dialer, Listener, PeerConnection, TransportError};
use cdrp_security::DeviceIdentity;
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};

pub use address::resolve_address;
pub use connection::QuicConnection;

const SERVER_NAME: &str = "crossdesk.device";
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const KEEP_ALIVE: Duration = Duration::from_secs(5);
const MAX_STREAMS: u32 = 16;

fn transport_config() -> Result<Arc<quinn::TransportConfig>, TransportError> {
    let mut config = quinn::TransportConfig::default();
    let idle = quinn::IdleTimeout::try_from(IDLE_TIMEOUT)
        .map_err(|error| TransportError::Other(error.to_string()))?;
    config
        .max_idle_timeout(Some(idle))
        .keep_alive_interval(Some(KEEP_ALIVE))
        .max_concurrent_bidi_streams(MAX_STREAMS.into())
        .max_concurrent_uni_streams(MAX_STREAMS.into());
    Ok(Arc::new(config))
}

fn other(error: impl std::fmt::Display) -> TransportError {
    TransportError::Other(error.to_string())
}

/// Accepts viewer connections on a UDP port.
#[derive(Debug)]
pub struct QuicListener {
    endpoint: quinn::Endpoint,
}

impl QuicListener {
    /// Binds to all interfaces (IPv6 dual-stack where available).
    pub fn bind(identity: &DeviceIdentity, port: u16) -> Result<Self, TransportError> {
        let address = SocketAddr::from((Ipv6Addr::UNSPECIFIED, port));
        Self::bind_to(identity, address)
            .or_else(|_| Self::bind_to(identity, SocketAddr::from(([0, 0, 0, 0], port))))
    }

    pub fn bind_to(identity: &DeviceIdentity, address: SocketAddr) -> Result<Self, TransportError> {
        let tls = tls::server_config(identity).map_err(other)?;
        let crypto = QuicServerConfig::try_from(tls).map_err(other)?;
        let mut config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
        config.transport_config(transport_config()?);
        let endpoint = quinn::Endpoint::server(config, address).map_err(other)?;
        Ok(Self { endpoint })
    }
}

#[async_trait]
impl Listener for QuicListener {
    async fn accept(&self) -> Option<Result<Arc<dyn PeerConnection>, TransportError>> {
        let incoming = self.endpoint.accept().await?;
        let result = match incoming.await {
            Ok(connection) => QuicConnection::new(connection)
                .map(|connection| Arc::new(connection) as Arc<dyn PeerConnection>),
            Err(error) => Err(TransportError::Connect(error.to_string())),
        };
        Some(result)
    }

    fn local_address(&self) -> Result<SocketAddr, TransportError> {
        self.endpoint.local_addr().map_err(other)
    }

    fn shutdown(&self) {
        self.endpoint.close(0u32.into(), b"shutdown");
    }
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

        let any_v6 = SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0));
        let mut endpoint = quinn::Endpoint::client(any_v6)
            .or_else(|_| quinn::Endpoint::client(SocketAddr::from(([0, 0, 0, 0], 0))))
            .map_err(other)?;
        endpoint.set_default_client_config(config);
        Ok(Self { endpoint })
    }
}

#[async_trait]
impl Dialer for QuicDialer {
    async fn dial(&self, address: SocketAddr) -> Result<Arc<dyn PeerConnection>, TransportError> {
        let connecting = self
            .endpoint
            .connect(address, SERVER_NAME)
            .map_err(|error| TransportError::Connect(error.to_string()))?;
        let connection = connecting
            .await
            .map_err(|error| TransportError::Connect(error.to_string()))?;
        Ok(Arc::new(QuicConnection::new(connection)?))
    }
}
