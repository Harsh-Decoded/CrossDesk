//! Data shapes exchanged with the React UI (camelCase JSON).
//!
//! Only these types cross the IPC boundary; every incoming value is validated before
//! it reaches the application layer.

use cdrp_application::host::ActiveSessionInfo;
use cdrp_application::ports::{ConsentRequest, TransferState, TransferUpdate};
use cdrp_discovery::DiscoveredDevice;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    AuthMethod, DeviceInfo, InputEvent, KeyCode, MonitorInfo, MouseButton, NormalizedPoint,
    Permission, PermissionSet, Platform, TrustedDevice, VideoSettings,
};
use cdrp_storage::{AppSettings, AuditRecord, SavedHost};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::CommandError;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PermissionsDto {
    pub view_screen: bool,
    pub control_input: bool,
    pub clipboard: bool,
    pub file_transfer: bool,
}

impl From<PermissionSet> for PermissionsDto {
    fn from(set: PermissionSet) -> Self {
        Self {
            view_screen: set.allows(Permission::ViewScreen),
            control_input: set.allows(Permission::ControlInput),
            clipboard: set.allows(Permission::Clipboard),
            file_transfer: set.allows(Permission::FileTransfer),
        }
    }
}

impl From<PermissionsDto> for PermissionSet {
    fn from(dto: PermissionsDto) -> Self {
        [
            (dto.view_screen, Permission::ViewScreen),
            (dto.control_input, Permission::ControlInput),
            (dto.clipboard, Permission::Clipboard),
            (dto.file_transfer, Permission::FileTransfer),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, permission)| permission)
        .collect()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDto {
    pub device_id: String,
    pub fingerprint: String,
    pub device_name: String,
    pub platform: &'static str,
    pub port: u16,
    pub addresses: Vec<String>,
    pub hosting: bool,
    pub unattended_enabled: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub device_name: String,
    pub port: u16,
    pub allow_attended: bool,
    pub unattended_permissions: PermissionsDto,
    pub clipboard_enabled: bool,
    pub file_transfer_enabled: bool,
    pub download_folder: String,
    pub launch_at_startup: bool,
    /// Windows only: let people connect while nobody is signed in.
    #[serde(default)]
    pub sign_in_access: bool,
    /// Whether this system has that feature at all (the page hides the switch otherwise).
    #[serde(default)]
    pub sign_in_access_available: bool,
}

impl SettingsDto {
    pub fn from_settings(settings: &AppSettings, download_folder: &std::path::Path) -> Self {
        Self {
            device_name: settings.device_name.clone(),
            port: settings.port,
            allow_attended: settings.allow_attended,
            unattended_permissions: settings.unattended_permissions.into(),
            clipboard_enabled: settings.clipboard_enabled,
            file_transfer_enabled: settings.file_transfer_enabled,
            download_folder: download_folder.display().to_string(),
            launch_at_startup: settings.launch_at_startup,
            sign_in_access: settings.sign_in_access,
            sign_in_access_available: cfg!(target_os = "windows"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerDto {
    pub name: String,
    pub device_id: String,
    pub platform: &'static str,
}

impl From<&DeviceInfo> for PeerDto {
    fn from(device: &DeviceInfo) -> Self {
        Self {
            name: device.name.as_str().to_owned(),
            device_id: device.fingerprint.device_id().to_string(),
            platform: device.platform.as_str(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NearbyDto {
    pub instance: String,
    pub name: String,
    pub device_id: Option<String>,
    pub platform: &'static str,
    pub addresses: Vec<String>,
}

impl From<&DiscoveredDevice> for NearbyDto {
    fn from(device: &DiscoveredDevice) -> Self {
        Self {
            instance: device.instance.clone(),
            name: device.name.clone(),
            device_id: device.fingerprint.map(|f| f.device_id().to_string()),
            platform: device.platform.as_str(),
            addresses: device.addresses.iter().map(ToString::to_string).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedHostDto {
    pub name: String,
    pub address: String,
    pub fingerprint: String,
    pub device_id: String,
    pub platform: &'static str,
    pub last_connected_unix: u64,
}

impl From<&SavedHost> for SavedHostDto {
    fn from(host: &SavedHost) -> Self {
        Self {
            name: host.name.clone(),
            address: host.address.clone(),
            fingerprint: host.fingerprint.to_hex(),
            device_id: host.fingerprint.device_id().to_string(),
            platform: host.platform.as_str(),
            last_connected_unix: host.last_connected_unix,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AuthMethodDto {
    Attended,
    Password,
    TrustedDevice,
}

impl From<AuthMethod> for AuthMethodDto {
    fn from(method: AuthMethod) -> Self {
        match method {
            AuthMethod::Attended => Self::Attended,
            AuthMethod::Password => Self::Password,
            AuthMethod::TrustedDevice => Self::TrustedDevice,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectDto {
    /// An IP address, a host name or a device ID of a device found on the network.
    pub address: String,
    pub method: AuthMethodDto,
    pub password: Option<Zeroizing<String>>,
    pub remember: bool,
}

impl std::fmt::Debug for ConnectDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectDto")
            .field("address", &self.address)
            .field("method", &self.method)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorDto {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

impl From<&MonitorInfo> for MonitorDto {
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerSessionDto {
    pub session_id: String,
    pub host: PeerDto,
    pub monitors: Vec<MonitorDto>,
    pub permissions: PermissionsDto,
    pub short_auth_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferDto {
    pub session_id: String,
    pub transfer_id: String,
    pub file_name: String,
    pub direction: &'static str,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub state: &'static str,
    pub detail: Option<String>,
}

impl From<&TransferUpdate> for TransferDto {
    fn from(update: &TransferUpdate) -> Self {
        Self {
            session_id: update.session_id.to_string(),
            transfer_id: update.transfer_id.to_string(),
            file_name: update.file_name.clone(),
            direction: match update.direction {
                TransferDirection::Upload => "upload",
                TransferDirection::Download => "download",
            },
            bytes_done: update.bytes_done,
            bytes_total: update.bytes_total,
            state: match update.state {
                TransferState::InProgress => "inProgress",
                TransferState::Completed => "completed",
                TransferState::Failed => "failed",
            },
            detail: update.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
/// `rename_all_fields`: the UI reads `sessionId`, not `session_id`, inside each variant.
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum ViewerEventDto {
    AwaitingApproval { short_auth_code: String },
    PermissionsChanged { permissions: PermissionsDto },
    ClipboardReceived,
    Disconnected { reason: &'static str },
    Transfer { transfer: TransferDto },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostSessionDto {
    pub session_id: String,
    pub viewer: PeerDto,
    pub method: AuthMethodDto,
    pub permissions: PermissionsDto,
    pub address: String,
}

impl From<&ActiveSessionInfo> for HostSessionDto {
    fn from(info: &ActiveSessionInfo) -> Self {
        Self {
            session_id: info.session_id.to_string(),
            viewer: (&info.viewer).into(),
            method: info.method.into(),
            permissions: info.permissions.into(),
            address: info.address.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum HostEventDto {
    SessionStarted {
        session: HostSessionDto,
    },
    SessionEnded {
        session_id: String,
        reason: &'static str,
    },
    PermissionsChanged {
        session_id: String,
        permissions: PermissionsDto,
    },
    AuthenticationFailed {
        address: String,
    },
    Transfer {
        transfer: TransferDto,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentRequestDto {
    pub request_id: String,
    pub viewer: PeerDto,
    pub address: String,
    pub requested: PermissionsDto,
    pub short_auth_code: String,
}

impl From<&ConsentRequest> for ConsentRequestDto {
    fn from(request: &ConsentRequest) -> Self {
        Self {
            request_id: request.id.clone(),
            viewer: (&request.viewer).into(),
            address: request.address.ip().to_string(),
            requested: request.requested.into(),
            short_auth_code: request.short_auth_code.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentAnswerDto {
    pub allow: bool,
    pub permissions: PermissionsDto,
    pub trust_device: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedDeviceDto {
    pub name: String,
    pub device_id: String,
    pub fingerprint: String,
    pub platform: &'static str,
    pub permissions: PermissionsDto,
    pub added_at_unix: u64,
    pub last_seen_unix: Option<u64>,
}

impl From<&TrustedDevice> for TrustedDeviceDto {
    fn from(trusted: &TrustedDevice) -> Self {
        Self {
            name: trusted.device.name.as_str().to_owned(),
            device_id: trusted.device.fingerprint.device_id().to_string(),
            fingerprint: trusted.device.fingerprint.to_hex(),
            platform: trusted.device.platform.as_str(),
            permissions: trusted.permissions.into(),
            added_at_unix: trusted.added_at_unix,
            last_seen_unix: trusted.last_seen_unix,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRecordDto {
    pub unix_time: u64,
    pub title: &'static str,
    pub device: Option<String>,
    pub detail: String,
}

impl From<AuditRecord> for AuditRecordDto {
    fn from(record: AuditRecord) -> Self {
        Self {
            unix_time: record.unix_time,
            title: record.title(),
            device: record.device,
            detail: record.detail,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseButtonDto {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum InputDto {
    Move {
        x: f32,
        y: f32,
    },
    Button {
        button: MouseButtonDto,
        pressed: bool,
    },
    Wheel {
        dx: i32,
        dy: i32,
    },
    Key {
        code: String,
        pressed: bool,
    },
    Text {
        text: String,
    },
}

impl TryFrom<InputDto> for InputEvent {
    type Error = CommandError;

    fn try_from(dto: InputDto) -> Result<Self, Self::Error> {
        let invalid = |e: cdrp_domain::input::InputError| CommandError::Invalid(e.to_string());
        Ok(match dto {
            InputDto::Move { x, y } => {
                InputEvent::MouseMove(NormalizedPoint::new(x, y).map_err(invalid)?)
            }
            InputDto::Button { button, pressed } => InputEvent::MouseButton {
                button: match button {
                    MouseButtonDto::Left => MouseButton::Left,
                    MouseButtonDto::Right => MouseButton::Right,
                    MouseButtonDto::Middle => MouseButton::Middle,
                    MouseButtonDto::Back => MouseButton::Back,
                    MouseButtonDto::Forward => MouseButton::Forward,
                },
                pressed,
            },
            InputDto::Wheel { dx, dy } => InputEvent::wheel(dx, dy).map_err(invalid)?,
            InputDto::Key { code, pressed } => {
                let evdev = cdrp_platform::keymap::dom_code_to_evdev(&code)
                    .ok_or_else(|| CommandError::Invalid(format!("unknown key {code}")))?;
                InputEvent::Key {
                    code: KeyCode::new(u32::from(evdev)).map_err(invalid)?,
                    pressed,
                }
            }
            InputDto::Text { text } => InputEvent::text(&text).map_err(invalid)?,
        })
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QualityDto {
    Smooth,
    Balanced,
    Sharp,
}

impl From<QualityDto> for VideoSettings {
    fn from(quality: QualityDto) -> Self {
        match quality {
            QualityDto::Smooth => VideoSettings::clamped(60, 6_000),
            QualityDto::Balanced => VideoSettings::clamped(30, 8_000),
            QualityDto::Sharp => VideoSettings::clamped(24, 20_000),
        }
    }
}

pub fn platform_name() -> &'static str {
    Platform::current().as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_fields_use_the_names_the_ui_reads() {
        let ended = HostEventDto::SessionEnded {
            session_id: "abc".to_owned(),
            reason: "done",
        };
        let json = serde_json::to_value(&ended).unwrap();
        assert_eq!(json["kind"], "sessionEnded");
        assert_eq!(json["sessionId"], "abc");

        let awaiting = ViewerEventDto::AwaitingApproval {
            short_auth_code: "418 902".to_owned(),
        };
        let json = serde_json::to_value(&awaiting).unwrap();
        assert_eq!(json["shortAuthCode"], "418 902");
    }

    #[test]
    fn permissions_round_trip() {
        for set in [
            PermissionSet::all(),
            PermissionSet::view_only(),
            PermissionSet::empty(),
        ] {
            let dto: PermissionsDto = set.into();
            assert_eq!(PermissionSet::from(dto), set);
        }
    }

    #[test]
    fn input_is_validated() {
        let ok: Result<InputEvent, _> = InputDto::Key {
            code: "KeyA".into(),
            pressed: true,
        }
        .try_into();
        assert!(ok.is_ok());
        let unknown: Result<InputEvent, _> = InputDto::Key {
            code: "Nope".into(),
            pressed: true,
        }
        .try_into();
        assert!(unknown.is_err());
        let off_screen: Result<InputEvent, _> = InputDto::Move { x: 2.0, y: 0.0 }.try_into();
        assert!(off_screen.is_err());
    }

    #[test]
    fn input_json_shape() {
        let dto: InputDto =
            serde_json::from_str(r#"{"kind":"button","button":"left","pressed":true}"#).unwrap();
        assert!(matches!(dto, InputDto::Button { pressed: true, .. }));
    }

    #[test]
    fn password_is_not_debug_printed() {
        let dto: ConnectDto = serde_json::from_str(
            r#"{"address":"a","method":"password","password":"hunter22","remember":false,"decodeInCore":false}"#,
        )
        .unwrap();
        assert!(!format!("{dto:?}").contains("hunter22"));
    }
}
