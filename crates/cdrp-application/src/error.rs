use cdrp_domain::CloseReason;
use cdrp_protocol::FrameError;
use thiserror::Error;

use crate::ports::{MediaError, StorageError, TransportError};

#[derive(Debug, Error)]
pub enum SessionError {
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error(transparent)]
    Frame(#[from] FrameError),
    #[error(transparent)]
    Media(#[from] MediaError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("protocol violation: {0}")]
    Protocol(&'static str),
    #[error("timed out waiting for {0}")]
    Timeout(&'static str),
    #[error("session closed: {0:?}")]
    Closed(CloseReason),
    #[error("the stream ended early")]
    StreamEnded,
    #[error("the file transfer was stopped")]
    TransferStopped,
    #[error("not permitted in this session")]
    NotPermitted,
    #[error("no such session")]
    UnknownSession,
}

impl SessionError {
    /// The close reason to report to the peer for this error.
    pub fn close_reason(&self) -> CloseReason {
        match self {
            Self::Closed(reason) => *reason,
            // A stream breaks when its connection is lost.
            Self::Transport(_) | Self::Timeout(_) | Self::Frame(FrameError::Io(_)) => {
                CloseReason::NetworkLost
            }
            _ => CloseReason::ProtocolViolation,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn a_broken_stream_is_a_lost_connection_and_nonsense_is_not() {
        let broken = SessionError::from(FrameError::Io(io::ErrorKind::ConnectionReset.into()));
        assert_eq!(broken.close_reason(), CloseReason::NetworkLost);
        let nonsense = SessionError::from(FrameError::TooLarge { size: 9, max: 8 });
        assert_eq!(nonsense.close_reason(), CloseReason::ProtocolViolation);
    }
}
