//! The streams that the other side opens during a session.

use std::sync::Arc;

use crate::ports::{IncomingStream, PeerConnection, TransportError};

/// A newer version may open a stream that this one does not know. Nobody opens many of them.
const MAX_IGNORED: u32 = 100;

/// Takes the streams one by one and passes over those that make no sense.
pub(crate) struct IncomingStreams {
    connection: Arc<dyn PeerConnection>,
    ignored: u32,
}

impl IncomingStreams {
    pub(crate) fn new(connection: Arc<dyn PeerConnection>) -> Self {
        Self {
            connection,
            ignored: 0,
        }
    }

    /// `None` when there will be no more: the connection is gone, or too many made no sense.
    pub(crate) async fn next(&mut self) -> Option<IncomingStream> {
        while self.ignored <= MAX_IGNORED {
            match self.connection.accept_stream().await {
                Ok(stream) => return Some(stream),
                Err(TransportError::UnusableStream(why)) => self.ignore(&why),
                Err(_) => return None,
            }
        }
        tracing::warn!("too many unexpected streams, taking no more of this connection");
        None
    }

    /// Counts a stream that the caller has no use for.
    pub(crate) fn ignore(&mut self, stream: &dyn std::fmt::Debug) {
        tracing::debug!(?stream, "ignoring unexpected stream");
        self.ignored += 1;
    }
}
