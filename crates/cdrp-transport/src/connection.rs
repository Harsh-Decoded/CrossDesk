use std::net::SocketAddr;

use async_trait::async_trait;
use cdrp_application::ports::{
    ByteReceiver, ByteSender, IncomingStream, PeerConnection, TransportError,
};
use cdrp_domain::{CloseReason, DeviceFingerprint};
use cdrp_protocol::StreamKind;
use cdrp_protocol::convert::close_reason_to_wire;
use cdrp_security::{
    EXPORTER_LABEL_PAKE, EXPORTER_LABEL_SAS, EXPORTER_LEN, fingerprint_from_certificate,
    short_auth_code,
};
use rustls::pki_types::CertificateDer;
use tokio::io::AsyncReadExt;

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

async fn write_tag(send: &mut quinn::SendStream, kind: StreamKind) -> Result<(), TransportError> {
    send.write_all(&[kind.tag()])
        .await
        .map_err(|error| TransportError::Other(error.to_string()))
}

async fn read_tag(recv: &mut quinn::RecvStream) -> Result<StreamKind, TransportError> {
    let tag = recv
        .read_u8()
        .await
        .map_err(|error| TransportError::Other(error.to_string()))?;
    StreamKind::from_tag(tag).ok_or(TransportError::UnknownStream(tag))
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
        write_tag(&mut send, kind).await?;
        Ok((Box::new(send), Box::new(recv)))
    }

    async fn open_unidirectional(&self, kind: StreamKind) -> Result<ByteSender, TransportError> {
        let mut send = self.inner.open_uni().await.map_err(map_connection_error)?;
        write_tag(&mut send, kind).await?;
        Ok(Box::new(send))
    }

    async fn accept_stream(&self) -> Result<IncomingStream, TransportError> {
        tokio::select! {
            bi = self.inner.accept_bi() => {
                let (send, mut recv) = bi.map_err(map_connection_error)?;
                let kind = read_tag(&mut recv).await?;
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
}
