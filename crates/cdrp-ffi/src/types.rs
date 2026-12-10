//! Plain data types shared with Kotlin and Swift.

use cdrp_application::ports::{TransferState, TransferUpdate};
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    DeviceInfo, EncodedFrame, InputEvent, MonitorInfo, MouseButton, Permission, PermissionSet,
};

use crate::error::FfiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiPermissions {
    pub view_screen: bool,
    pub control_input: bool,
    pub clipboard: bool,
    pub file_transfer: bool,
}

impl From<PermissionSet> for FfiPermissions {
    fn from(set: PermissionSet) -> Self {
        Self {
            view_screen: set.allows(Permission::ViewScreen),
            control_input: set.allows(Permission::ControlInput),
            clipboard: set.allows(Permission::Clipboard),
            file_transfer: set.allows(Permission::FileTransfer),
        }
    }
}

impl From<FfiPermissions> for PermissionSet {
    fn from(value: FfiPermissions) -> Self {
        [
            (value.view_screen, Permission::ViewScreen),
            (value.control_input, Permission::ControlInput),
            (value.clipboard, Permission::Clipboard),
            (value.file_transfer, Permission::FileTransfer),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, permission)| permission)
        .collect()
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiPeer {
    pub name: String,
    pub device_id: String,
    pub fingerprint: String,
    pub platform: String,
}

impl From<&DeviceInfo> for FfiPeer {
    fn from(device: &DeviceInfo) -> Self {
        Self {
            name: device.name.as_str().to_owned(),
            device_id: device.fingerprint.device_id().to_string(),
            fingerprint: device.fingerprint.to_hex(),
            platform: device.platform.as_str().to_owned(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMonitor {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

impl From<&MonitorInfo> for FfiMonitor {
    fn from(monitor: &MonitorInfo) -> Self {
        Self {
            id: monitor.id,
            name: monitor.name.clone(),
            width: monitor.width,
            height: monitor.height,
            primary: monitor.primary,
        }
    }
}

impl From<FfiMonitor> for MonitorInfo {
    fn from(monitor: FfiMonitor) -> Self {
        Self {
            id: monitor.id,
            name: monitor.name,
            x: 0,
            y: 0,
            width: monitor.width,
            height: monitor.height,
            primary: monitor.primary,
        }
    }
}

/// One H.264 Annex-B access unit.
#[derive(Clone, uniffi::Record)]
pub struct FfiFrame {
    pub data: Vec<u8>,
    pub keyframe: bool,
    pub width: u32,
    pub height: u32,
    pub timestamp_us: u64,
}

impl std::fmt::Debug for FfiFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FfiFrame({} bytes)", self.data.len())
    }
}

impl From<EncodedFrame> for FfiFrame {
    fn from(frame: EncodedFrame) -> Self {
        Self {
            data: frame.data,
            keyframe: frame.keyframe,
            width: frame.width,
            height: frame.height,
            timestamp_us: frame.timestamp_us,
        }
    }
}

impl From<FfiFrame> for EncodedFrame {
    fn from(frame: FfiFrame) -> Self {
        Self {
            data: frame.data,
            keyframe: frame.keyframe,
            width: frame.width,
            height: frame.height,
            timestamp_us: frame.timestamp_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAuthMethod {
    Attended,
    Password,
    TrustedDevice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiMouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl From<FfiMouseButton> for MouseButton {
    fn from(button: FfiMouseButton) -> Self {
        match button {
            FfiMouseButton::Left => MouseButton::Left,
            FfiMouseButton::Right => MouseButton::Right,
            FfiMouseButton::Middle => MouseButton::Middle,
            FfiMouseButton::Back => MouseButton::Back,
            FfiMouseButton::Forward => MouseButton::Forward,
        }
    }
}

impl From<MouseButton> for FfiMouseButton {
    fn from(button: MouseButton) -> Self {
        match button {
            MouseButton::Left => FfiMouseButton::Left,
            MouseButton::Right => FfiMouseButton::Right,
            MouseButton::Middle => FfiMouseButton::Middle,
            MouseButton::Back => FfiMouseButton::Back,
            MouseButton::Forward => FfiMouseButton::Forward,
        }
    }
}

/// Input as seen by a mobile host: pointer in 0..1, keys as evdev codes.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiInputEvent {
    Pointer {
        x: f32,
        y: f32,
    },
    Button {
        button: FfiMouseButton,
        pressed: bool,
    },
    Wheel {
        dx: i32,
        dy: i32,
    },
    Key {
        evdev: u32,
        pressed: bool,
    },
    Text {
        text: String,
    },
}

impl From<&InputEvent> for FfiInputEvent {
    fn from(event: &InputEvent) -> Self {
        match event {
            InputEvent::MouseMove(point) => Self::Pointer {
                x: point.x(),
                y: point.y(),
            },
            InputEvent::MouseButton { button, pressed } => Self::Button {
                button: (*button).into(),
                pressed: *pressed,
            },
            InputEvent::MouseWheel { dx, dy } => Self::Wheel { dx: *dx, dy: *dy },
            InputEvent::Key { code, pressed } => Self::Key {
                evdev: u32::from(code.evdev()),
                pressed: *pressed,
            },
            InputEvent::Text(text) => Self::Text { text: text.clone() },
        }
    }
}

impl TryFrom<FfiInputEvent> for InputEvent {
    type Error = FfiError;

    fn try_from(event: FfiInputEvent) -> Result<Self, Self::Error> {
        let invalid = |e: cdrp_domain::input::InputError| FfiError::Invalid(e.to_string());
        Ok(match event {
            FfiInputEvent::Pointer { x, y } => {
                InputEvent::MouseMove(cdrp_domain::NormalizedPoint::new(x, y).map_err(invalid)?)
            }
            FfiInputEvent::Button { button, pressed } => InputEvent::MouseButton {
                button: button.into(),
                pressed,
            },
            FfiInputEvent::Wheel { dx, dy } => InputEvent::wheel(dx, dy).map_err(invalid)?,
            FfiInputEvent::Key { evdev, pressed } => InputEvent::Key {
                code: cdrp_domain::KeyCode::new(evdev).map_err(invalid)?,
                pressed,
            },
            FfiInputEvent::Text { text } => InputEvent::text(&text).map_err(invalid)?,
        })
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTransfer {
    pub transfer_id: String,
    pub file_name: String,
    pub upload: bool,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub finished: bool,
    pub failed: bool,
    pub detail: Option<String>,
}

impl From<&TransferUpdate> for FfiTransfer {
    fn from(update: &TransferUpdate) -> Self {
        Self {
            transfer_id: update.transfer_id.to_string(),
            file_name: update.file_name.clone(),
            upload: update.direction == TransferDirection::Upload,
            bytes_done: update.bytes_done,
            bytes_total: update.bytes_total,
            finished: update.state != TransferState::InProgress,
            failed: update.state == TransferState::Failed,
            detail: update.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiSessionInfo {
    pub session_id: String,
    pub host: FfiPeer,
    pub monitors: Vec<FfiMonitor>,
    pub permissions: FfiPermissions,
    pub short_auth_code: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiSavedHost {
    pub name: String,
    pub address: String,
    pub fingerprint: String,
    pub device_id: String,
    pub platform: String,
    pub last_connected_unix: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiNearbyDevice {
    pub instance: String,
    pub name: String,
    pub device_id: Option<String>,
    pub platform: String,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiDevice {
    pub device_id: String,
    pub fingerprint: String,
    pub name: String,
    pub platform: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiConsentRequest {
    /// Names the request in [`crate::ConsentHandler::dismiss`].
    pub id: String,
    pub viewer: FfiPeer,
    pub address: String,
    pub requested: FfiPermissions,
    pub short_auth_code: String,
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct FfiConsentDecision {
    pub allow: bool,
    pub permissions: FfiPermissions,
    pub trust_device: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiHostSession {
    pub session_id: String,
    pub viewer: FfiPeer,
    pub permissions: FfiPermissions,
    pub address: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTrustedDevice {
    pub device: FfiPeer,
    pub permissions: FfiPermissions,
    pub added_at_unix: u64,
    pub last_seen_unix: Option<u64>,
}

/// One line of the activity list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiAuditRecord {
    pub unix_time: u64,
    pub title: String,
    pub device_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiHostConfig {
    pub port: u16,
    pub allow_attended: bool,
    pub clipboard_enabled: bool,
    pub file_transfer_enabled: bool,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiViewerEvent {
    AwaitingApproval { short_auth_code: String },
    PermissionsChanged { permissions: FfiPermissions },
    ClipboardReceived,
    Disconnected { reason: String },
    Transfer { transfer: FfiTransfer },
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiHostEvent {
    SessionStarted {
        session_id: String,
        viewer: FfiPeer,
        permissions: FfiPermissions,
    },
    SessionEnded {
        session_id: String,
        reason: String,
    },
    PermissionsChanged {
        session_id: String,
        permissions: FfiPermissions,
    },
    AuthenticationFailed {
        address: String,
    },
    Transfer {
        transfer: FfiTransfer,
    },
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum FfiQuality {
    Smooth,
    Balanced,
    Sharp,
}
