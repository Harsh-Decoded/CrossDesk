//! The other device during a session: its name, its screens, and what may be done there.

use cdrp_domain::{DeviceInfo, MonitorInfo, Permission, PermissionSet, Platform};
use serde::{Deserialize, Serialize};

use crate::words::{KeyAction, key_actions, kind_of, phone_buttons};

/// What a connected person may do. Seeing the screen is always part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rights {
    /// Hear what the device plays. Never its microphone.
    pub hear: bool,
    pub control: bool,
    pub clipboard: bool,
    pub files: bool,
}

/// One of the [`Rights`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Right {
    Hear,
    Control,
    Clipboard,
    Files,
}

impl Rights {
    /// The same rights, but with this one on or off.
    #[must_use]
    pub const fn with(mut self, right: Right, on: bool) -> Self {
        match right {
            Right::Hear => self.hear = on,
            Right::Control => self.control = on,
            Right::Clipboard => self.clipboard = on,
            Right::Files => self.files = on,
        }
        self
    }
}

impl From<PermissionSet> for Rights {
    fn from(set: PermissionSet) -> Self {
        Self {
            hear: set.allows(Permission::Sound),
            control: set.allows(Permission::ControlInput),
            clipboard: set.allows(Permission::Clipboard),
            files: set.allows(Permission::FileTransfer),
        }
    }
}

impl From<Rights> for PermissionSet {
    fn from(rights: Rights) -> Self {
        [
            (rights.hear, Permission::Sound),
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
    /// The ID of the screen that a session shows at the start.
    pub first_screen: Option<u32>,
    /// Whether its mouse pointer is shown at the start. `None` if that cannot be chosen there. Who
    /// may not control it always sees the pointer, and gets no choice.
    pub shows_pointer: Option<bool>,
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
        shows_pointer: Option<bool>,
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
            first_screen: first_screen(monitors),
            shows_pointer,
            rights: permissions.into(),
            keys: key_actions(host.platform, here),
            buttons: phone_buttons(host.platform),
        }
    }
}

/// The main screen, or the first one if none is marked. The other device chooses the same way.
fn first_screen(monitors: &[MonitorInfo]) -> Option<u32> {
    monitors
        .iter()
        .find(|monitor| monitor.primary)
        .or_else(|| monitors.first())
        .map(|monitor| monitor.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{DeviceFingerprint, DeviceName};

    fn monitor(id: u32, width: u32, height: u32) -> MonitorInfo {
        MonitorInfo {
            id,
            name: String::new(),
            x: 0,
            y: 0,
            width,
            height,
            primary: false,
        }
    }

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
        let host = DeviceInfo {
            fingerprint: DeviceFingerprint::from_bytes([1; 32]),
            name: DeviceName::new("Front desk PC").unwrap(),
            platform: Platform::Windows,
        };
        let screen = RemoteScreen::new(
            &host,
            &[monitor(4, 1920, 1080), monitor(7, 1280, 1024)],
            PermissionSet::view_only(),
            None,
            Platform::Linux,
        );
        assert_eq!(screen.screens[0].label, "Screen 1, 1920 × 1080");
        assert_eq!(screen.screens[1].id, 7);
        assert!(!screen.is_phone && !screen.rights.control);
    }

    #[test]
    fn a_session_starts_with_the_main_screen() {
        let left = monitor(4, 1920, 1080);
        let main = MonitorInfo {
            primary: true,
            ..monitor(7, 1280, 1024)
        };
        assert_eq!(first_screen(&[left.clone(), main]), Some(7));
        assert_eq!(first_screen(&[left, monitor(7, 1280, 1024)]), Some(4));
        assert_eq!(first_screen(&[]), None);
    }
}
