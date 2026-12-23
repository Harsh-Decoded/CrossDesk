//! The other device during a session: its name, its screens, and what may be done there.

use cdrp_domain::{DeviceInfo, MonitorInfo, Permission, PermissionSet, Platform};
use serde::{Deserialize, Serialize};

use crate::words::{KeyAction, key_actions, kind_of, phone_buttons};

/// What a connected person may do. Seeing the screen is always part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rights {
    pub control: bool,
    pub clipboard: bool,
    pub files: bool,
}

impl From<PermissionSet> for Rights {
    fn from(set: PermissionSet) -> Self {
        Self {
            control: set.allows(Permission::ControlInput),
            clipboard: set.allows(Permission::Clipboard),
            files: set.allows(Permission::FileTransfer),
        }
    }
}

impl From<Rights> for PermissionSet {
    fn from(rights: Rights) -> Self {
        [
            (rights.control, Permission::ControlInput),
            (rights.clipboard, Permission::Clipboard),
            (rights.files, Permission::FileTransfer),
        ]
        .into_iter()
        .filter(|(allowed, _)| *allowed)
        .fold(Self::view_only(), |set, (_, permission)| {
            set.with(permission)
        })
    }
}

/// One screen of the other device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenChoice {
    pub id: u32,
    /// "Screen 1, 1920 × 1080"
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteScreen {
    pub device_id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    /// It has Back and Home instead of a keyboard.
    pub is_phone: bool,
    pub screens: Vec<ScreenChoice>,
    pub rights: Rights,
    /// For the menu "Keys", or "Phone".
    pub keys: Vec<KeyAction>,
    /// Back, Home and Recent of a phone. Empty for a computer.
    pub buttons: Vec<KeyAction>,
}

impl RemoteScreen {
    pub(crate) fn new(
        host: &DeviceInfo,
        monitors: &[MonitorInfo],
        permissions: PermissionSet,
        here: Platform,
    ) -> Self {
        Self {
            device_id: host.fingerprint.device_id().to_string(),
            name: host.name.to_string(),
            platform: host.platform.as_str().to_owned(),
            is_phone: kind_of(host.platform) == "phone",
            screens: monitors
                .iter()
                .zip(1..)
                .map(|(monitor, number)| ScreenChoice {
                    id: monitor.id,
                    label: format!("Screen {number}, {} × {}", monitor.width, monitor.height),
                })
                .collect(),
            rights: permissions.into(),
            keys: key_actions(host.platform, here),
            buttons: phone_buttons(host.platform),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{DeviceFingerprint, DeviceName};

    #[test]
    fn seeing_the_screen_cannot_be_taken_away() {
        assert_eq!(
            PermissionSet::from(Rights::default()),
            PermissionSet::view_only()
        );
        for set in [PermissionSet::all(), PermissionSet::view_only()] {
            assert_eq!(PermissionSet::from(Rights::from(set)), set);
        }
    }

    #[test]
    fn screens_are_counted_from_one() {
        let monitor = |id, width, height| MonitorInfo {
            id,
            name: String::new(),
            x: 0,
            y: 0,
            width,
            height,
            primary: id == 4,
        };
        let host = DeviceInfo {
            fingerprint: DeviceFingerprint::from_bytes([1; 32]),
            name: DeviceName::new("Front desk PC").unwrap(),
            platform: Platform::Windows,
        };
        let screen = RemoteScreen::new(
            &host,
            &[monitor(4, 1920, 1080), monitor(7, 1280, 1024)],
            PermissionSet::view_only(),
            Platform::Linux,
        );
        assert_eq!(screen.screens[0].label, "Screen 1, 1920 × 1080");
        assert_eq!(screen.screens[1].id, 7);
        assert!(!screen.is_phone && !screen.rights.control);
    }
}
