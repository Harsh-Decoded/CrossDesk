//! Who may connect while nobody is signed in.

use cdrp_application::host::HostPolicy;
use cdrp_storage::AppSettings;

/// The owner's settings, narrowed for the sign-in screen: nobody is there to answer a
/// request, and there is no user whose clipboard, files or sound could be shared.
pub fn sign_in_policy(settings: &AppSettings) -> HostPolicy {
    let mut policy = settings.host_policy();
    policy.allow_attended = false;
    policy.clipboard_enabled = false;
    policy.file_transfer_enabled = false;
    policy.sound_enabled = false;
    policy
}

#[cfg(test)]
mod tests {
    use cdrp_domain::Permission;

    use super::*;

    #[test]
    fn sign_in_screen_allows_only_viewing_and_control() {
        let policy = sign_in_policy(&AppSettings::default());
        assert!(!policy.allow_attended);
        let cap = policy.permission_cap();
        assert!(cap.allows(Permission::ViewScreen));
        assert!(cap.allows(Permission::ControlInput));
        assert!(!cap.allows(Permission::Clipboard));
        assert!(!cap.allows(Permission::FileTransfer));
        assert!(!cap.allows(Permission::Sound));
    }
}
