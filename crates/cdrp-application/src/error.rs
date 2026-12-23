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
            Self::Transport(_) | Self::Timeout(_) => CloseReason::NetworkLost,
            _ => CloseReason::ProtocolViolation,
        }
    }
}
