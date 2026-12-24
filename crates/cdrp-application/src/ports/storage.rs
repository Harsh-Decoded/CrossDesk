//! Persistence ports: trusted devices, downloads, outgoing files, audit trail.

use std::sync::Arc;

use async_trait::async_trait;
use cdrp_domain::transfer::{SafeFileName, TransferDirection};
use cdrp_domain::{
    AuthMethod, CloseReason, DeviceFingerprint, PermissionSet, SessionId, TrustedDevice,
};
use serde::{Deserialize, Serialize};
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
///
/// Dropping it without `commit` must remove that temporary file: a session can end in the middle
/// of a transfer, and then nothing else runs.
#[async_trait]
pub trait IncomingFile: Send {
    async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError>;
    /// Moves the file into place and returns its final path.
    async fn commit(self: Box<Self>) -> Result<String, StorageError>;
}

/// Where received files are saved.
#[async_trait]
pub trait DownloadStore: Send + Sync {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError>;
    /// Makes a folder in this one. If the name is taken it gets a number, as with files.
    async fn new_folder(&self, name: &SafeFileName) -> Result<NewFolder, StorageError>;
}

/// A folder in a [`DownloadStore`].
pub struct NewFolder {
    /// Saves files into the folder.
    pub store: Arc<dyn DownloadStore>,
    pub path: String,
}

impl std::fmt::Debug for NewFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewFolder").finish_non_exhaustive()
    }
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
        session_id: SessionId,
        viewer: DeviceFingerprint,
        viewer_name: String,
        address: String,
        method: AuthMethod,
        permissions: PermissionSet,
    },
    /// What the viewer may do changed during the session.
    PermissionsChanged {
        session_id: SessionId,
        viewer: DeviceFingerprint,
        viewer_name: String,
        permissions: PermissionSet,
    },
    SessionEnded {
        session_id: SessionId,
        viewer: DeviceFingerprint,
        viewer_name: String,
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
        name: String,
    },
    DeviceRevoked {
        device: DeviceFingerprint,
        name: String,
    },
    /// Files came from the viewer, or went to it. Never says which files.
    FilesMoved {
        viewer: DeviceFingerprint,
        viewer_name: String,
        direction: TransferDirection,
        files: usize,
        bytes: u64,
    },
    SettingsChanged {
        setting: ChangedSetting,
    },
}

/// A setting that decides what others can do on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangedSetting {
    /// Who can connect.
    Access,
    Password,
    Clipboard,
    Files,
    Sound,
    DeviceName,
    /// Windows: others can also connect before anyone signs in (ADR-013).
    SignInAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditKind {
    SessionStarted,
    PermissionsChanged,
    SessionEnded,
    ScreenNotShared,
    AuthenticationFailed,
    DeviceTrusted,
    DeviceRevoked,
    /// One file or several.
    FileReceived,
    FileSent,
    SettingsChanged,
    /// Written by another version.
    #[serde(other)]
    Other,
}

/// One line of the activity log, as it is stored. Lines written before 1.4.0 have only the first
/// four values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub unix_time: u64,
    pub kind: AuditKind,
    /// Short device ID (never a secret).
    pub device: Option<String>,
    /// A sentence, in old lines only.
    #[serde(default)]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<AuthMethod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<PermissionSet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<CloseReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    /// How many files. Lines from before 1.5.0 do not say it: there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<ChangedSetting>,
}

impl AuditRecord {
    /// A line with a kind and a time, and nothing else.
    pub fn new(kind: AuditKind, unix_time: u64) -> Self {
        Self {
            unix_time,
            kind,
            device: None,
            detail: String::new(),
            session: None,
            name: None,
            address: None,
            method: None,
            permissions: None,
            reason: None,
            bytes: None,
            files: None,
            setting: None,
        }
    }

    pub fn from_event(event: AuditEvent, unix_time: u64) -> Self {
        let line = |kind| Self::new(kind, unix_time);
        let about = |kind, device: DeviceFingerprint, name: String| Self {
            device: Some(device.device_id().to_string()),
            name: Some(name),
            ..Self::new(kind, unix_time)
        };
        match event {
            AuditEvent::SessionStarted {
                session_id,
                viewer,
                viewer_name,
                address,
                method,
                permissions,
            } => Self {
                session: Some(session_id),
                address: Some(address),
                method: Some(method),
                permissions: Some(permissions),
                ..about(AuditKind::SessionStarted, viewer, viewer_name)
            },
            AuditEvent::PermissionsChanged {
                session_id,
                viewer,
                viewer_name,
                permissions,
            } => Self {
                session: Some(session_id),
                permissions: Some(permissions),
                ..about(AuditKind::PermissionsChanged, viewer, viewer_name)
            },
            AuditEvent::SessionEnded {
                session_id,
                viewer,
                viewer_name,
                reason,
            } => Self {
                session: Some(session_id),
                reason: Some(reason),
                ..about(AuditKind::SessionEnded, viewer, viewer_name)
            },
            AuditEvent::ScreenNotShared {
                viewer,
                viewer_name,
                address,
                method,
                reason,
            } => Self {
                address: Some(address),
                method: Some(method),
                reason: Some(reason),
                ..about(AuditKind::ScreenNotShared, viewer, viewer_name)
            },
            AuditEvent::AuthenticationFailed { address, method } => Self {
                address: Some(address),
                method: Some(method),
                ..line(AuditKind::AuthenticationFailed)
            },
            AuditEvent::DeviceTrusted { device, name } => {
                about(AuditKind::DeviceTrusted, device, name)
            }
            AuditEvent::DeviceRevoked { device, name } => {
                about(AuditKind::DeviceRevoked, device, name)
            }
            AuditEvent::FilesMoved {
                viewer,
                viewer_name,
                direction,
                files,
                bytes,
            } => Self {
                bytes: Some(bytes),
                files: Some(files),
                ..about(moved(direction), viewer, viewer_name)
            },
            AuditEvent::SettingsChanged { setting } => Self {
                setting: Some(setting),
                ..line(AuditKind::SettingsChanged)
            },
        }
    }
}

const fn moved(direction: TransferDirection) -> AuditKind {
    match direction {
        TransferDirection::Upload => AuditKind::FileReceived,
        TransferDirection::Download => AuditKind::FileSent,
    }
}

pub trait AuditLog: Send + Sync {
    fn record(&self, event: AuditEvent);
}
