//! Network port. The QUIC adapter lives in `cdrp-transport`.

use std::net::SocketAddr;
use std::sync::Arc;

use async_trait::async_trait;
use cdrp_domain::{CloseReason, DeviceFingerprint};
use cdrp_protocol::StreamKind;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite};

pub type ByteSender = Box<dyn AsyncWrite + Send + Unpin>;
pub type ByteReceiver = Box<dyn AsyncRead + Send + Unpin>;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("could not connect: {0}")]
    Connect(String),
    /// The other device takes nobody more at the moment.
    #[error("the other device is busy")]
    Busy,
    #[error("connection closed")]
    Closed,
    /// Only this stream. The connection and its other streams go on.
    #[error("the peer opened a stream that cannot be used: {0}")]
    UnusableStream(String),
    #[error("transport error: {0}")]
    Other(String),
}

/// A stream the peer opened.
pub enum IncomingStream {
    Bidirectional {
        kind: StreamKind,
        send: ByteSender,
        recv: ByteReceiver,
    },
    Unidirectional {
        kind: StreamKind,
        recv: ByteReceiver,
    },
}

impl std::fmt::Debug for IncomingStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bidirectional { kind, .. } => write!(f, "Bidirectional({kind:?})"),
            Self::Unidirectional { kind, .. } => write!(f, "Unidirectional({kind:?})"),
        }
    }
}

/// An authenticated-encryption connection to one peer.
#[async_trait]
pub trait PeerConnection: Send + Sync {
    /// Fingerprint of the key the peer proved during the TLS handshake.
    fn peer_fingerprint(&self) -> DeviceFingerprint;
    fn peer_address(&self) -> SocketAddr;
    /// Value unique to this connection, used to bind SPAKE2 confirmation.
    fn channel_binding(&self) -> Result<Vec<u8>, TransportError>;
    /// 6-digit code both users can compare.
    fn short_auth_code(&self) -> Result<String, TransportError>;
    async fn open_bidirectional(
        &self,
        kind: StreamKind,
    ) -> Result<(ByteSender, ByteReceiver), TransportError>;
    async fn open_unidirectional(&self, kind: StreamKind) -> Result<ByteSender, TransportError>;
    /// How much the peer can have sent on one stream before anybody here has read it.
    fn unread_limit(&self) -> u64;
    /// Waits for the next stream that the peer opens.
    async fn accept_stream(&self) -> Result<IncomingStream, TransportError>;
    fn close(&self, reason: CloseReason);
    /// Resolves when the connection is gone for any reason.
    async fn closed(&self);
    /// What the peer gave as the reason when it closed the connection. `None` while the connection
    /// is there, when it got lost, and when the peer said nothing.
    fn closed_by_peer(&self) -> Option<CloseReason>;
}

#[async_trait]
pub trait Dialer: Send + Sync {
    async fn dial(&self, address: SocketAddr) -> Result<Arc<dyn PeerConnection>, TransportError>;
    /// Returns when the end of a connection that was closed just now is on its way to the other
    /// side, so that the program may end.
    async fn flush_closed(&self);
}

#[async_trait]
pub trait Listener: Send + Sync {
    /// Waits for the next incoming connection. `None` once the listener is shut down.
    async fn accept(&self) -> Option<Result<Arc<dyn PeerConnection>, TransportError>>;
    fn local_address(&self) -> Result<SocketAddr, TransportError>;
    /// Closes every connection and takes no more. Returns when that is on its way to everybody,
    /// so that the program may end.
    async fn shutdown(&self);
}
