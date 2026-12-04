use std::sync::Arc;

use cdrp_domain::{DeviceName, Permission, PermissionSet};
use cdrp_security::PasswordVerifier;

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
        cap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_switches_cap_permissions() {
        let mut policy = HostPolicy::new(DeviceName::new("pc").unwrap());
        assert_eq!(policy.permission_cap(), PermissionSet::all());
        policy.clipboard_enabled = false;
        policy.file_transfer_enabled = false;
        let cap = policy.permission_cap();
        assert!(!cap.allows(Permission::Clipboard));
        assert!(!cap.allows(Permission::FileTransfer));
        assert!(cap.allows(Permission::ControlInput));
    }
}
