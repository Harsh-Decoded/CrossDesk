//! Typed reading and writing of the control stream.

use std::time::Duration;

use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::error::SessionError;
use crate::ports::{ByteReceiver, ByteSender};

const MAX_BYTES: usize = StreamKind::Control.max_message_bytes();

pub(crate) struct ControlReader {
    recv: ByteReceiver,
}

impl ControlReader {
    pub(crate) fn new(recv: ByteReceiver) -> Self {
        Self { recv }
    }

    /// Next message body, or `None` when the peer closed the stream.
    pub(crate) async fn next(&mut self) -> Result<Option<Body>, SessionError> {
        let message: Option<pb::ControlMessage> = read_message(&mut self.recv, MAX_BYTES).await?;
        match message {
            None => Ok(None),
            Some(pb::ControlMessage { body: Some(body) }) => Ok(Some(body)),
            Some(pb::ControlMessage { body: None }) => {
                Err(SessionError::Protocol("empty control message"))
            }
        }
    }

    /// Like [`Self::next`] but fails on timeout or end of stream.
    pub(crate) async fn expect(
        &mut self,
        what: &'static str,
        timeout: Duration,
    ) -> Result<Body, SessionError> {
        match tokio::time::timeout(timeout, self.next()).await {
            Err(_) => Err(SessionError::Timeout(what)),
            Ok(Ok(Some(body))) => Ok(body),
            Ok(Ok(None)) => Err(SessionError::Protocol("control stream ended")),
            Ok(Err(error)) => Err(error),
        }
    }
}

pub(crate) struct ControlWriter {
    send: ByteSender,
}

impl ControlWriter {
    pub(crate) fn new(send: ByteSender) -> Self {
        Self { send }
    }

    pub(crate) async fn send(&mut self, body: Body) -> Result<(), SessionError> {
        let message = pb::ControlMessage { body: Some(body) };
        write_message(&mut self.send, &message, MAX_BYTES).await?;
        self.send
            .flush()
            .await
            .map_err(cdrp_protocol::FrameError::Io)?;
        Ok(())
    }

    pub(crate) async fn finish(mut self) {
        // Best effort: the connection may already be gone.
        let _ = self.send.shutdown().await;
    }
}

/// Sends queued control messages until cancelled or a `Goodbye` is written.
pub(crate) async fn run_writer(
    mut writer: ControlWriter,
    mut outgoing: mpsc::Receiver<Body>,
    cancel: CancellationToken,
) {
    loop {
        let body = tokio::select! {
            body = outgoing.recv() => body,
            () = cancel.cancelled() => {
                // Drain what is queued (e.g. Goodbye) before stopping.
                outgoing.try_recv().ok()
            }
        };
        let Some(body) = body else { break };
        let is_goodbye = matches!(body, Body::Goodbye(_));
        if writer.send(body).await.is_err() || is_goodbye {
            break;
        }
    }
    writer.finish().await;
}
