//! A connection inside this program, for a side that does strange things. Its pipes hold only a few
//! bytes, so whoever does not read holds up the other side at once.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use cdrp_application::CancellationToken;
use cdrp_application::ports::{
    ByteReceiver, ByteSender, Dialer, IncomingStream, Listener, PeerConnection, TransportError,
};
use cdrp_domain::{CloseReason, DeviceFingerprint, PROTOCOL_VERSION};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::sync::{Mutex, mpsc};

/// Less than the smallest message.
const PIPE_BYTES: usize = 4;
const CONTROL_BYTES: usize = StreamKind::Control.max_message_bytes();

/// Both ends of one connection know this.
#[derive(Default)]
struct Link {
    over: CancellationToken,
    /// Which end closed it, and why.
    closed: OnceLock<(DeviceFingerprint, CloseReason)>,
}

type Opened = Result<IncomingStream, TransportError>;

pub struct PipeEnd {
    me: DeviceFingerprint,
    peer: DeviceFingerprint,
    link: Arc<Link>,
    to_peer: mpsc::UnboundedSender<Opened>,
    from_peer: Mutex<mpsc::UnboundedReceiver<Opened>>,
}

/// The viewer's end and the host's end.
pub fn pipe(viewer: DeviceFingerprint) -> (Arc<PipeEnd>, Arc<PipeEnd>) {
    let host = DeviceFingerprint::from_bytes([7; 32]);
    let link = Arc::new(Link::default());
    let (to_host, from_viewer) = mpsc::unbounded_channel();
    let (to_viewer, from_host) = mpsc::unbounded_channel();
    let end = |me, peer, to_peer, from_peer| {
        Arc::new(PipeEnd {
            me,
            peer,
            link: Arc::clone(&link),
            to_peer,
            from_peer: Mutex::new(from_peer),
        })
    };
    (
        end(viewer, host, to_host, from_host),
        end(host, viewer, to_viewer, from_viewer),
    )
}

impl PipeEnd {
    /// The network is gone: nobody closed the connection.
    pub fn lose(&self) {
        self.link.over.cancel();
    }

    /// Opens a stream that the other side does not know, as a later version may do.
    pub fn open_strange_stream(&self) {
        let strange = TransportError::UnusableStream("unknown tag 9".to_owned());
        let _ = self.to_peer.send(Err(strange));
    }

    fn open(&self, stream: IncomingStream) -> Result<(), TransportError> {
        self.to_peer
            .send(Ok(stream))
            .map_err(|_| TransportError::Closed)
    }
}

#[async_trait]
impl PeerConnection for PipeEnd {
    fn peer_fingerprint(&self) -> DeviceFingerprint {
        self.peer
    }
    fn peer_address(&self) -> SocketAddr {
        "127.0.0.1:1".parse().unwrap()
    }
    fn channel_binding(&self) -> Result<Vec<u8>, TransportError> {
        Ok(vec![1; 32])
    }
    fn short_auth_code(&self) -> Result<String, TransportError> {
        Ok("123 456".to_owned())
    }
    async fn open_bidirectional(
        &self,
        kind: StreamKind,
    ) -> Result<(ByteSender, ByteReceiver), TransportError> {
        let (mine, theirs) = tokio::io::duplex(PIPE_BYTES);
        let (recv, send) = tokio::io::split(mine);
        let (their_recv, their_send) = tokio::io::split(theirs);
        self.open(IncomingStream::Bidirectional {
            kind,
            send: Box::new(their_send),
            recv: Box::new(their_recv),
        })?;
        Ok((Box::new(send), Box::new(recv)))
    }
    async fn open_unidirectional(&self, kind: StreamKind) -> Result<ByteSender, TransportError> {
        let (send, recv) = tokio::io::duplex(PIPE_BYTES);
        self.open(IncomingStream::Unidirectional {
            kind,
            recv: Box::new(recv),
        })?;
        Ok(Box::new(send))
    }
    fn unread_limit(&self) -> u64 {
        PIPE_BYTES as u64
    }
    async fn accept_stream(&self) -> Result<IncomingStream, TransportError> {
        let mut streams = self.from_peer.lock().await;
        tokio::select! {
            stream = streams.recv() => stream.unwrap_or(Err(TransportError::Closed)),
            () = self.link.over.cancelled() => Err(TransportError::Closed),
        }
    }
    fn close(&self, reason: CloseReason) {
        if !self.link.over.is_cancelled() {
            let _ = self.link.closed.set((self.me, reason));
            self.link.over.cancel();
        }
    }
    async fn closed(&self) {
        self.link.over.cancelled().await;
    }
    fn closed_by_peer(&self) -> Option<CloseReason> {
        let (who, reason) = self.link.closed.get()?;
        (*who == self.peer).then_some(*reason)
    }
}

/// A door with one visitor.
pub struct OneVisitor {
    visitor: Arc<PipeEnd>,
    is_in: AtomicBool,
}

impl OneVisitor {
    pub fn new(visitor: Arc<PipeEnd>) -> Self {
        Self {
            visitor,
            is_in: AtomicBool::new(false),
        }
    }
}

#[async_trait]
impl Listener for OneVisitor {
    async fn accept(&self) -> Option<Result<Arc<dyn PeerConnection>, TransportError>> {
        if self.is_in.swap(true, Ordering::SeqCst) {
            std::future::pending().await
        } else {
            Some(Ok(self.visitor.clone()))
        }
    }
    fn local_address(&self) -> Result<SocketAddr, TransportError> {
        Err(TransportError::Closed)
    }
    async fn shutdown(&self) {
        self.visitor.lose();
    }
}

/// Always gets the same connection.
pub struct OneHost(pub Arc<PipeEnd>);

#[async_trait]
impl Dialer for OneHost {
    async fn dial(&self, _: SocketAddr) -> Result<Arc<dyn PeerConnection>, TransportError> {
        Ok(self.0.clone())
    }
    async fn flush_closed(&self) {}
}

/// One side of the control stream, message by message.
pub struct Talk {
    pub send: ByteSender,
    pub recv: ByteReceiver,
}

impl Talk {
    pub async fn say(&mut self, body: Body) {
        let message = pb::ControlMessage { body: Some(body) };
        write_message(&mut self.send, &message, CONTROL_BYTES)
            .await
            .unwrap();
    }

    pub async fn hear(&mut self) -> Body {
        let message = read_message::<_, pb::ControlMessage>(&mut self.recv, CONTROL_BYTES).await;
        message.unwrap().unwrap().body.unwrap()
    }
}

pub fn hello(method: pb::AuthMethod) -> Body {
    Body::Hello(pb::Hello {
        protocol_version: PROTOCOL_VERSION,
        auth_method: method.into(),
        requested_permissions: u32::MAX,
        ..pb::Hello::default()
    })
}
