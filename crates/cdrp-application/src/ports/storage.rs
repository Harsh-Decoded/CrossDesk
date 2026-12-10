//! Persistence ports: trusted devices, downloads, outgoing files, audit trail.

use async_trait::async_trait;
use cdrp_domain::transfer::SafeFileName;
use cdrp_domain::{AuthMethod, CloseReason, DeviceFingerprint, PermissionSet, TrustedDevice};
use thiserror::Error;

use super::ByteReceiver;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("storage I/O error: {0}")]
    Io(String),
    #[error("stored data is corrupt: {0}")]
    Corrupt(String),
}

/// Devices the host owner enrolled for unattended access.
pub trait TrustStore: Send + Sync {
    fn find(&self, fingerprint: &DeviceFingerprint) -> Option<TrustedDevice>;
    fn list(&self) -> Vec<TrustedDevice>;
    fn add(&self, device: TrustedDevice) -> Result<(), StorageError>;
    fn remove(&self, fingerprint: &DeviceFingerprint) -> Result<bool, StorageError>;
    fn mark_seen(&self, fingerprint: &DeviceFingerprint, unix_time: u64);
}

/// A file being received. Data goes to a temporary file until `commit`.
#[async_trait]
pub trait IncomingFile: Send {
    async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError>;
    /// Moves the file into place and returns its final path.
    async fn commit(self: Box<Self>) -> Result<String, StorageError>;
    async fn discard(self: Box<Self>);
}

/// Where received files are saved.
#[async_trait]
pub trait DownloadStore: Send + Sync {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError>;
}

/// A local file the user chose to send.
pub struct OutgoingFile {
    pub name: String,
    pub size: u64,
    pub reader: ByteReceiver,
}

impl std::fmt::Debug for OutgoingFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutgoingFile")
            .field("name", &self.name)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// Security-relevant events. Never contains secrets or file/clipboard contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditEvent {
    SessionStarted {
        viewer: DeviceFingerprint,
        viewer_name: String,
        address: String,
        method: AuthMethod,
        permissions: PermissionSet,
    },
    SessionEnded {
        viewer: DeviceFingerprint,
        reason: CloseReason,
    },
    /// The viewer signed in, but no session started: the screen was declined or unavailable,
    /// or the viewer left while it was being opened.
    ScreenNotShared {
        viewer: DeviceFingerprint,
        viewer_name: String,
        address: String,
        method: AuthMethod,
        reason: CloseReason,
    },
    AuthenticationFailed {
        address: String,
        method: AuthMethod,
    },
    DeviceTrusted {
        device: DeviceFingerprint,
    },
    DeviceRevoked {
        device: DeviceFingerprint,
    },
    FileReceived {
        viewer: DeviceFingerprint,
        bytes: u64,
    },
    SettingsChanged {
        what: String,
    },
}

pub trait AuditLog: Send + Sync {
    fn record(&self, event: AuditEvent);
}
