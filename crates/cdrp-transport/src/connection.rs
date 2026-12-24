use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::ports::{
    ByteReceiver, ByteSender, IncomingStream, PeerConnection, TransportError,
};
use cdrp_domain::{CloseReason, DeviceFingerprint};
use cdrp_protocol::convert::{close_reason_from_wire, close_reason_to_wire};
use cdrp_protocol::{StreamKind, pb};
use cdrp_security::{
    EXPORTER_LABEL_PAKE, EXPORTER_LABEL_SAS, EXPORTER_LEN, fingerprint_from_certificate,
    short_auth_code,
};
use rustls::pki_types::CertificateDer;
use tokio::io::{AsyncReadExt, AsyncWrite};

use crate::UNREAD_LIMIT;

/// Whoever opens a stream sends its first byte at once.
const TAG_TIME: Duration = Duration::from_secs(10);

/// A QUIC connection whose peer key fingerprint is already known.
#[derive(Debug)]
pub struct QuicConnection {
    inner: quinn::Connection,
    peer: DeviceFingerprint,
}

impl QuicConnection {
    pub(crate) fn new(inner: quinn::Connection) -> Result<Self, TransportError> {
        let peer = peer_fingerprint(&inner)?;
        Ok(Self { inner, peer })
    }

    fn export(&self, label: &[u8]) -> Result<Vec<u8>, TransportError> {
        let mut output = vec![0u8; EXPORTER_LEN];
        self.inner
            .export_keying_material(&mut output, label, b"")
            .map_err(|_| TransportError::Other("keying material export failed".to_owned()))?;
        Ok(output)
    }
}

fn peer_fingerprint(connection: &quinn::Connection) -> Result<DeviceFingerprint, TransportError> {
    let missing = || TransportError::Connect("peer sent no certificate".to_owned());
    let identity = connection.peer_identity().ok_or_else(missing)?;
    let chain = identity
        .downcast::<Vec<CertificateDer<'static>>>()
        .map_err(|_| missing())?;
    let certificate = chain.first().ok_or_else(missing)?;
    fingerprint_from_certificate(certificate.as_ref())
        .map_err(|error| TransportError::Connect(error.to_string()))
}

fn map_connection_error(error: quinn::ConnectionError) -> TransportError {
    match error {
        quinn::ConnectionError::ApplicationClosed(_)
        | quinn::ConnectionError::LocallyClosed
        | quinn::ConnectionError::ConnectionClosed(_)
        | quinn::ConnectionError::TimedOut
        | quinn::ConnectionError::Reset => TransportError::Closed,
        other => TransportError::Other(other.to_string()),
    }
}

/// Why a connection could not be made.
pub(crate) fn dial_error(error: quinn::ConnectionError) -> TransportError {
    match error {
        quinn::ConnectionError::ConnectionClosed(close)
            if close.error_code == quinn::TransportErrorCode::CONNECTION_REFUSED =>
        {
            TransportError::Busy
        }
        other => TransportError::Connect(other.to_string()),
    }
}

/// The reason that a peer named with [`PeerConnection::close`]. Code 0 names none.
fn named_reason(code: quinn::VarInt) -> Option<CloseReason> {
    let code = i32::try_from(code.into_inner()).ok()?;
    match pb::CloseReason::try_from(code).ok()? {
        pb::CloseReason::Unspecified => None,
        reason => Some(close_reason_from_wire(reason)),
    }
}

/// Files wait for the picture, the keys and the clipboard, which all have the usual priority 0.
fn set_priority(send: &quinn::SendStream, kind: StreamKind) {
    if matches!(kind, StreamKind::File | StreamKind::CopiedFile) {
        // Fails only for a stream that is over.
        let _ = send.set_priority(-1);
    }
}

/// QUIC takes seconds of sound when the network is slow. Whoever ends this stream wants no more
/// sound to leave, so what waits is thrown away.
struct SoundStream(quinn::SendStream);

impl Drop for SoundStream {
    fn drop(&mut self) {
        let _ = self.0.reset(quinn::VarInt::from_u32(0));
    }
}

impl AsyncWrite for SoundStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        AsyncWrite::poll_write(Pin::new(&mut self.0), context, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_flush(Pin::new(&mut self.0), context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_shutdown(Pin::new(&mut self.0), context)
    }
}

async fn write_tag(send: &mut quinn::SendStream, kind: StreamKind) -> Result<(), TransportError> {
    send.write_all(&[kind.tag()])
        .await
        .map_err(|error| TransportError::Other(error.to_string()))
}

/// A stream says what it is with its first byte. If it does not, only this stream is of no use.
async fn read_tag(recv: &mut quinn::RecvStream) -> Result<StreamKind, TransportError> {
    let unusable = |why: String| TransportError::UnusableStream(why);
    let tag = tokio::time::timeout(TAG_TIME, recv.read_u8())
        .await
        .map_err(|_| unusable("it says nothing".to_owned()))?
        .map_err(|error| unusable(error.to_string()))?;
    StreamKind::from_tag(tag).ok_or_else(|| unusable(format!("unknown tag {tag}")))
}

#[async_trait]
impl PeerConnection for QuicConnection {
    fn peer_fingerprint(&self) -> DeviceFingerprint {
        self.peer
    }

    fn peer_address(&self) -> SocketAddr {
        self.inner.remote_address()
    }

    fn channel_binding(&self) -> Result<Vec<u8>, TransportError> {
        self.export(EXPORTER_LABEL_PAKE)
    }

    fn short_auth_code(&self) -> Result<String, TransportError> {
        Ok(short_auth_code(&self.export(EXPORTER_LABEL_SAS)?))
    }

    async fn open_bidirectional(
        &self,
        kind: StreamKind,
    ) -> Result<(ByteSender, ByteReceiver), TransportError> {
        let (mut send, recv) = self.inner.open_bi().await.map_err(map_connection_error)?;
        set_priority(&send, kind);
        write_tag(&mut send, kind).await?;
        Ok((Box::new(send), Box::new(recv)))
    }

    async fn open_unidirectional(&self, kind: StreamKind) -> Result<ByteSender, TransportError> {
        let mut send = self.inner.open_uni().await.map_err(map_connection_error)?;
        write_tag(&mut send, kind).await?;
        if kind == StreamKind::Sound {
            return Ok(Box::new(SoundStream(send)));
        }
        Ok(Box::new(send))
    }

    fn unread_limit(&self) -> u64 {
        UNREAD_LIMIT.into()
    }

    async fn accept_stream(&self) -> Result<IncomingStream, TransportError> {
        tokio::select! {
            bi = self.inner.accept_bi() => {
                let (send, mut recv) = bi.map_err(map_connection_error)?;
                let kind = read_tag(&mut recv).await?;
                set_priority(&send, kind);
                Ok(IncomingStream::Bidirectional { kind, send: Box::new(send), recv: Box::new(recv) })
            }
            uni = self.inner.accept_uni() => {
                let mut recv = uni.map_err(map_connection_error)?;
                let kind = read_tag(&mut recv).await?;
                Ok(IncomingStream::Unidirectional { kind, recv: Box::new(recv) })
            }
        }
    }

    fn close(&self, reason: CloseReason) {
        let code = close_reason_to_wire(reason) as u32;
        self.inner.close(code.into(), b"");
    }

    async fn closed(&self) {
        self.inner.closed().await;
    }

    fn closed_by_peer(&self) -> Option<CloseReason> {
        match self.inner.close_reason()? {
            quinn::ConnectionError::ApplicationClosed(close) => named_reason(close.error_code),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use cdrp_application::ports::Listener;
    use cdrp_security::DeviceIdentity;
    use tokio::io::AsyncWriteExt;

    use super::*;
    use crate::{QuicDialer, QuicListener};

    async fn open_with(connection: &quinn::Connection, first_bytes: &[u8]) {
        let mut stream = connection.open_uni().await.unwrap();
        stream.write_all(first_bytes).await.unwrap();
        stream.finish().unwrap();
    }

    async fn two_ends() -> (Arc<dyn PeerConnection>, QuicConnection) {
        let any_port = "127.0.0.1:0".parse().unwrap();
        let identity = DeviceIdentity::generate().unwrap();
        let listener = QuicListener::bind_to(&identity, any_port).unwrap();
        let address = listener.local_address().unwrap();
        let dialer = QuicDialer::new(&DeviceIdentity::generate().unwrap()).unwrap();
        let (accepted, dialed) = tokio::join!(listener.accept(), dialer.connect(address));
        (accepted.unwrap().unwrap(), dialed.unwrap())
    }

    /// The sound that waits is from before the permission was taken away, for example.
    #[tokio::test(flavor = "multi_thread")]
    async fn sound_that_still_waits_is_not_sent_after_the_end() {
        let (here, there) = two_ends().await;
        let much = vec![1; 200_000];
        for (kind, arrives) in [(StreamKind::Video, true), (StreamKind::Sound, false)] {
            let mut stream = there.open_unidirectional(kind).await.unwrap();
            stream.write_all(&much).await.unwrap();
            let accepted = here.accept_stream().await.unwrap();
            let IncomingStream::Unidirectional { mut recv, .. } = accepted else {
                panic!("it goes one way");
            };
            drop(stream);
            let read = recv.read_to_end(&mut Vec::new()).await;
            assert_eq!(read.is_ok(), arrives, "{kind:?}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_strange_stream_does_not_end_the_others() {
        let (here, there) = two_ends().await;
        let there = there.inner;

        open_with(&there, &[0x7f]).await;
        open_with(&there, &[]).await;
        for _ in 0..2 {
            let strange = here.accept_stream().await;
            assert!(matches!(strange, Err(TransportError::UnusableStream(_))));
        }
        open_with(&there, &[StreamKind::Input.tag()]).await;
        let known = here.accept_stream().await.unwrap();
        assert!(matches!(
            known,
            IncomingStream::Unidirectional {
                kind: StreamKind::Input,
                ..
            }
        ));
    }
}
