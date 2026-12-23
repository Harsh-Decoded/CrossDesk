use std::sync::Arc;

use cdrp_domain::{DeviceName, Permission, PermissionSet};
use cdrp_security::PasswordVerifier;

use crate::ports::ChangedSetting;

/// Host owner's settings that decide who may connect and what they may do.
#[derive(Debug, Clone)]
pub struct HostPolicy {
    pub device_name: DeviceName,
    /// Ask the person at the host to approve unknown viewers.
    pub allow_attended: bool,
    /// Unattended access. `None` disables password login.
    pub unattended_password: Option<Arc<PasswordVerifier>>,
    /// Permissions granted after a correct password.
    pub unattended_permissions: PermissionSet,
    /// Global switches. When off, no session gets these permissions.
    pub clipboard_enabled: bool,
    pub file_transfer_enabled: bool,
    pub sound_enabled: bool,
}

impl HostPolicy {
    pub fn new(device_name: DeviceName) -> Self {
        Self {
            device_name,
            allow_attended: true,
            unattended_password: None,
            unattended_permissions: PermissionSet::all(),
            clipboard_enabled: true,
            file_transfer_enabled: true,
            sound_enabled: true,
        }
    }

    /// Upper bound for any session, after global switches.
    pub fn permission_cap(&self) -> PermissionSet {
        let mut cap = PermissionSet::all();
        if !self.clipboard_enabled {
            cap = cap.without(Permission::Clipboard);
        }
        if !self.file_transfer_enabled {
            cap = cap.without(Permission::FileTransfer);
        }
        if !self.sound_enabled {
            cap = cap.without(Permission::Sound);
        }
        cap
    }

    /// What is different in `new`, for the activity log.
    pub fn changes_to(&self, new: &Self) -> Vec<ChangedSetting> {
        let had_password = self.unattended_password.is_some();
        let has_password = new.unattended_password.is_some();
        let same_password = match (&self.unattended_password, &new.unattended_password) {
            (Some(old), Some(new)) => old.is_same_as(new),
            _ => true,
        };
        [
            (
                self.allow_attended != new.allow_attended || had_password != has_password,
                ChangedSetting::Access,
            ),
            (!same_password, ChangedSetting::Password),
            (
                self.clipboard_enabled != new.clipboard_enabled,
                ChangedSetting::Clipboard,
            ),
            (
                self.file_transfer_enabled != new.file_transfer_enabled,
                ChangedSetting::Files,
            ),
            (
                self.sound_enabled != new.sound_enabled,
                ChangedSetting::Sound,
            ),
            (
                self.device_name != new.device_name,
                ChangedSetting::DeviceName,
            ),
        ]
        .into_iter()
        .filter(|(changed, _)| *changed)
        .map(|(_, setting)| setting)
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_changes_are_reported() {
        let old = HostPolicy::new(DeviceName::new("pc").unwrap());
        assert!(old.changes_to(&old).is_empty());

        let with_password = |password: &str| HostPolicy {
            unattended_password: Some(Arc::new(PasswordVerifier::create(password).unwrap())),
            ..old.clone()
        };
        let first = with_password("long enough pw");
        assert_eq!(old.changes_to(&first), [ChangedSetting::Access]);
        assert!(first.changes_to(&first).is_empty());
        let second = with_password("another long pw");
        assert_eq!(first.changes_to(&second), [ChangedSetting::Password]);

        let more = HostPolicy {
            clipboard_enabled: false,
            file_transfer_enabled: false,
            sound_enabled: false,
            device_name: DeviceName::new("other pc").unwrap(),
            ..old.clone()
        };
        assert_eq!(
            old.changes_to(&more),
            [
                ChangedSetting::Clipboard,
                ChangedSetting::Files,
                ChangedSetting::Sound,
                ChangedSetting::DeviceName
            ]
        );
    }

    #[test]
    fn global_switches_cap_permissions() {
        let mut policy = HostPolicy::new(DeviceName::new("pc").unwrap());
        assert_eq!(policy.permission_cap(), PermissionSet::all());
        policy.clipboard_enabled = false;
        policy.file_transfer_enabled = false;
        policy.sound_enabled = false;
        let cap = policy.permission_cap();
        assert!(!cap.allows(Permission::Clipboard));
        assert!(!cap.allows(Permission::FileTransfer));
        assert!(!cap.allows(Permission::Sound));
        assert!(cap.allows(Permission::ControlInput));
    }
}
