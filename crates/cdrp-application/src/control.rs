//! Typed reading and writing of the control stream.

use std::time::Duration;

use cdrp_domain::CloseReason;
use cdrp_protocol::convert::close_reason_to_wire;
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{FrameError, StreamKind, pb, read_message, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::error::SessionError;
use crate::ports::{ByteReceiver, ByteSender};

/// How long to wait for somebody who is told that it is over. It is over anyway.
pub(crate) const GOODBYE_TIME: Duration = Duration::from_secs(1);
const MAX_BYTES: usize = StreamKind::Control.max_message_bytes();
/// As long as a connection may be silent before it counts as lost.
const SEND_TIME: Duration = Duration::from_secs(30);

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

    /// Fails when the other side takes nothing for [`SEND_TIME`].
    pub(crate) async fn send(&mut self, body: Body) -> Result<(), SessionError> {
        let message = pb::ControlMessage { body: Some(body) };
        let sending = async {
            write_message(&mut self.send, &message, MAX_BYTES).await?;
            self.send.flush().await.map_err(FrameError::Io)
        };
        let sent = tokio::time::timeout(SEND_TIME, sending).await;
        sent.map_err(|_| SessionError::Timeout("room for a message"))??;
        Ok(())
    }

    pub(crate) async fn finish(mut self) {
        // Best effort: the connection may already be gone.
        let _ = self.send.shutdown().await;
    }

    /// Says why it is over, if the other side still listens. The close code of the connection says
    /// it too, so nobody waits long for that.
    pub(crate) async fn say_goodbye(mut self, reason: CloseReason) {
        let goodbye = pb::Goodbye {
            reason: close_reason_to_wire(reason).into(),
        };
        let saying = async {
            let _ = self.send(Body::Goodbye(goodbye)).await;
            self.finish().await;
        };
        let _ = tokio::time::timeout(GOODBYE_TIME, saying).await;
    }
}

/// Sends queued messages in a task of its own, so that a side that does not read holds up nothing
/// else. The queue closes when the other side takes no messages any more. The task ends when this
/// is dropped.
pub(crate) struct WriterTask {
    task: JoinHandle<Option<ControlWriter>>,
    stop: DropGuard,
}

impl WriterTask {
    /// `first` gets out also when it is over at once.
    pub(crate) fn start(
        writer: ControlWriter,
        first: Option<Body>,
        outgoing: mpsc::Receiver<Body>,
    ) -> Self {
        let stop = CancellationToken::new();
        Self {
            task: tokio::spawn(send_queued(writer, first, outgoing, stop.clone())),
            stop: stop.drop_guard(),
        }
    }

    /// Ends the task with a goodbye. Messages that still wait are not sent any more.
    ///
    /// Returns whether the goodbye got out. It does not when the other side takes no messages.
    pub(crate) async fn say_goodbye(self, reason: CloseReason) -> bool {
        let Self { mut task, stop } = self;
        drop(stop);
        let saying = async {
            let Ok(Some(writer)) = (&mut task).await else {
                return false;
            };
            writer.say_goodbye(reason).await;
            true
        };
        let said = tokio::time::timeout(GOODBYE_TIME, saying).await;
        // It may still be in the middle of a message that nobody takes.
        task.abort();
        said.unwrap_or(false)
    }
}

/// Returns the writer when it is stopped between two messages.
async fn send_queued(
    mut writer: ControlWriter,
    first: Option<Body>,
    mut outgoing: mpsc::Receiver<Body>,
    stop: CancellationToken,
) -> Option<ControlWriter> {
    let mut next = first;
    loop {
        if let Some(body) = next
            && let Err(error) = writer.send(body).await
        {
            tracing::debug!(%error, "the other side takes no messages any more");
            return None;
        }
        next = stop.run_until_cancelled(outgoing.recv()).await.flatten();
        if next.is_none() {
            return Some(writer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_first_message_gets_out_when_it_is_over_at_once() {
        let (here, there) = tokio::io::duplex(1024);
        let (_outgoing, queue) = mpsc::channel(1);
        let first = Body::SessionStarted(pb::SessionStarted::default());
        let writing = WriterTask::start(ControlWriter::new(Box::new(here)), Some(first), queue);

        assert!(writing.say_goodbye(CloseReason::HostDisconnected).await);

        let mut reader = ControlReader::new(Box::new(there));
        let received = [reader.next().await, reader.next().await];
        assert!(matches!(
            received,
            [
                Ok(Some(Body::SessionStarted(_))),
                Ok(Some(Body::Goodbye(_)))
            ]
        ));
    }
}
