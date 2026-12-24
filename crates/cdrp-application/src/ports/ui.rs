//! Ports the UI implements: consent prompts and event observers.

use std::net::SocketAddr;

use async_trait::async_trait;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    CloseReason, DeviceInfo, MonitorInfo, Permission, PermissionSet, SessionId, SoundProblem,
    TransferId,
};

use crate::host::ActiveSessionInfo;

/// Shown to the person at the host when someone asks to connect.
#[derive(Debug, Clone)]
pub struct ConsentRequest {
    /// Names the request in [`ConsentPrompt::dismiss`].
    pub id: String,
    pub viewer: DeviceInfo,
    pub address: SocketAddr,
    pub requested: PermissionSet,
    /// The most that anyone may get here now: the settings can switch something off for everyone.
    pub most: PermissionSet,
    /// Same code is shown on the viewer. If they differ, someone is in the middle.
    pub short_auth_code: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentDecision {
    Accept {
        permissions: PermissionSet,
        /// Enroll the viewer for future unattended access.
        trust_device: bool,
    },
    Deny,
}

#[async_trait]
pub trait ConsentPrompt: Send + Sync {
    async fn ask(&self, request: ConsentRequest) -> ConsentDecision;
    /// The host stopped waiting for an answer to request `id`: the viewer left, or nobody
    /// answered in time. Take the question off the screen; a late answer is ignored.
    fn dismiss(&self, id: &str);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferState {
    InProgress,
    Completed,
    Failed,
    /// Someone at either end stopped it.
    Stopped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransferUpdate {
    pub session_id: SessionId,
    pub transfer_id: TransferId,
    pub file_name: String,
    /// Set for files that somebody copied and pastes: how many were copied beside this one.
    pub pasted_with: Option<usize>,
    /// The number of the copy, if they were copied on this device: see
    /// [`CopiedHere`](super::CopiedHere).
    pub copied_here: Option<u64>,
    pub direction: TransferDirection,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub state: TransferState,
    /// Final path for completed downloads, or an error text for failures.
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub enum HostEvent {
    SessionStarted(ActiveSessionInfo),
    PermissionsChanged {
        session_id: SessionId,
        permissions: PermissionSet,
    },
    SessionEnded {
        session_id: SessionId,
        reason: CloseReason,
    },
    AuthenticationFailed {
        address: SocketAddr,
    },
    Transfer(TransferUpdate),
}

pub trait HostObserver: Send + Sync {
    fn on_host_event(&self, event: HostEvent);
}

/// Why copied files cannot be pasted on the other device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteProblem {
    /// The host does not allow files.
    NotAllowed,
    /// The host does not share its clipboard.
    ClipboardNotAllowed,
    /// The host does not let this person use its mouse and keyboard.
    ControlNotAllowed,
    /// The person at this device switched the clipboard off.
    ClipboardOff,
    /// The host is older than 1.5.0.
    OldVersion,
    /// The host is a phone.
    Phone,
    /// The host is a computer where files cannot be on the clipboard.
    NotPossible,
    TooMany,
    /// The system of the other device has no room for a path.
    PathTooLong,
    /// Something in a folder cannot be read.
    Unreadable,
    /// Copied before the session, or while it was not allowed.
    CopiedBefore,
    /// Only links and the like.
    NothingToCopy,
}

impl PasteProblem {
    /// Why files cannot be copied on one device and pasted on the other now. The rights are those
    /// of [`PermissionSet::copied_files`].
    pub const fn of_session(allowed: PermissionSet, is_clipboard_on: bool) -> Option<Self> {
        if !allowed.allows(Permission::FileTransfer) {
            Some(Self::NotAllowed)
        } else if !allowed.allows(Permission::Clipboard) {
            Some(Self::ClipboardNotAllowed)
        } else if !allowed.allows(Permission::ControlInput) {
            Some(Self::ControlNotAllowed)
        } else if !is_clipboard_on {
            Some(Self::ClipboardOff)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub enum ViewerEvent {
    /// Attended mode: waiting for the host user. Show this code to the user.
    AwaitingApproval {
        short_auth_code: String,
        /// The host has a password too. Also true when it does not tell.
        has_password: bool,
    },
    Connected {
        session_id: SessionId,
        host: DeviceInfo,
        monitors: Vec<MonitorInfo>,
        active_monitor: u32,
        permissions: PermissionSet,
    },
    PermissionsChanged {
        permissions: PermissionSet,
    },
    ClipboardReceived,
    PasteProblem(PasteProblem),
    /// Why there is no sound although it is on, or `None` when there is some again.
    SoundChanged {
        problem: Option<SoundProblem>,
    },
    Disconnected {
        reason: CloseReason,
    },
    Transfer(TransferUpdate),
}

pub trait ViewerObserver: Send + Sync {
    fn on_viewer_event(&self, event: ViewerEvent);
}
