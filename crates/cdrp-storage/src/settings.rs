//! User settings saved as JSON.

use std::path::PathBuf;
use std::sync::Arc;

use cdrp_application::host::HostPolicy;
use cdrp_application::ports::StorageError;
use cdrp_domain::{DeviceName, Permission, PermissionSet, Platform};
use cdrp_presentation::{Access, AccessSettings, Theme};
use cdrp_protocol::DEFAULT_PORT;
use cdrp_security::PasswordVerifier;
use serde::{Deserialize, Serialize};

use crate::json_file::{read_json, write_json};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub device_name: String,
    pub port: u16,
    /// Listen for incoming connections.
    pub hosting_enabled: bool,
    pub allow_attended: bool,
    pub unattended_password: Option<PasswordVerifier>,
    pub unattended_permissions: PermissionSet,
    pub clipboard_enabled: bool,
    pub file_transfer_enabled: bool,
    /// Others can be allowed to hear what this device plays.
    pub sound_enabled: bool,
    pub download_folder: Option<PathBuf>,
    pub launch_at_startup: bool,
    /// Windows: people with the password, and trusted devices, may also connect while
    /// nobody is signed in (ADR-013). Only together with a password.
    pub sign_in_access: bool,
    /// The service that shares the sign-in screen has copies of this device's files. It lets
    /// people in with them until it is told to delete them.
    pub sign_in_copies: bool,
    pub theme: Theme,
    /// When this device controls a computer: show the mouse pointer of that computer too.
    pub show_other_pointer: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            device_name: default_device_name(),
            port: DEFAULT_PORT,
            hosting_enabled: true,
            allow_attended: true,
            unattended_password: None,
            unattended_permissions: PermissionSet::usual(),
            clipboard_enabled: true,
            file_transfer_enabled: true,
            // Android asks the person first, when they switch it on.
            sound_enabled: Platform::current() != Platform::Android,
            download_folder: None,
            launch_at_startup: false,
            sign_in_access: false,
            sign_in_copies: false,
            theme: Theme::default(),
            show_other_pointer: true,
        }
    }
}

fn default_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| DeviceName::new(name).is_ok())
        .unwrap_or_else(|| "Unnamed device".to_owned())
}

impl AppSettings {
    /// "Who can connect". `hosting` says if others can reach this device right now.
    pub fn access(&self, hosting: bool) -> Access {
        Access::from_settings(AccessSettings {
            hosting,
            may_ask: self.allow_attended,
            password_set: self.unattended_password.is_some(),
        })
    }

    /// Without a password in the choice, an old one must not let anyone in any more. Choosing
    /// "Nobody" keeps it, because then nobody can use it.
    pub fn set_access(&mut self, access: Access) {
        self.hosting_enabled = access.hosting();
        if !access.hosting() {
            return;
        }
        self.allow_attended = access.may_ask();
        if !access.needs_password() {
            self.unattended_password = None;
            self.sign_in_access = false;
        }
    }

    pub fn host_policy(&self) -> HostPolicy {
        let mut policy = HostPolicy::new(DeviceName::sanitize_or_default(&self.device_name));
        policy.allow_attended = self.allow_attended;
        policy.unattended_password = self.unattended_password.clone().map(Arc::new);
        policy.unattended_permissions = self.unattended_permissions;
        policy.clipboard_enabled = self.clipboard_enabled;
        policy.file_transfer_enabled = self.file_transfer_enabled;
        policy.sound_enabled = self.sound_enabled;
        policy
    }
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> Result<AppSettings, StorageError> {
        let mut settings: AppSettings = read_json(&self.path)?.unwrap_or_default();
        // Before 1.4.0 nobody noted the copies, and there did not have to be a password.
        settings.sign_in_copies |= settings.sign_in_access;
        settings.sign_in_access &= settings.unattended_password.is_some();
        // Who knows an old password was never allowed to hear. Without one nobody is meant yet, so
        // a first password is offered with the same ticks as in a new app.
        if settings.unattended_password.is_none() && self.is_from_before_sound()? {
            let rights = settings.unattended_permissions;
            settings.unattended_permissions = rights.with(Permission::Sound);
        }
        Ok(settings)
    }

    fn is_from_before_sound(&self) -> Result<bool, StorageError> {
        #[derive(Deserialize)]
        struct Sound {
            sound_enabled: Option<bool>,
        }
        let file: Option<Sound> = read_json(&self.path)?;
        Ok(file.is_some_and(|sound| sound.sound_enabled.is_none()))
    }

    pub fn save(&self, settings: &AppSettings) -> Result<(), StorageError> {
        write_json(&self.path, settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing_and_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let mut settings = store.load().unwrap();
        assert_eq!(settings.port, DEFAULT_PORT);
        settings.clipboard_enabled = false;
        settings.unattended_password = Some(PasswordVerifier::create("long enough pw").unwrap());
        store.save(&settings).unwrap();

        let loaded = store.load().unwrap();
        assert!(!loaded.clipboard_enabled);
        assert!(loaded.unattended_password.is_some());
        let policy = loaded.host_policy();
        assert!(!policy.clipboard_enabled);
        assert!(policy.unattended_password.is_some());
    }

    #[test]
    fn who_can_connect_becomes_three_settings() {
        let password = || Some(PasswordVerifier::create("long enough pw").unwrap());
        let mut settings = AppSettings {
            unattended_password: password(),
            sign_in_access: true,
            ..AppSettings::default()
        };
        assert_eq!(settings.access(true), Access::AskOrPassword);

        settings.set_access(Access::OnlyPassword);
        assert_eq!(settings.access(true), Access::OnlyPassword);

        settings.set_access(Access::Nobody);
        assert!(!settings.hosting_enabled && settings.unattended_password.is_some());
        assert_eq!(settings.access(false), Access::Nobody);

        settings.set_access(Access::Ask);
        assert_eq!(settings.access(true), Access::Ask);
        assert!(settings.unattended_password.is_none() && !settings.sign_in_access);
    }

    #[test]
    fn access_before_sign_in_needs_a_password() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let mut settings = AppSettings {
            sign_in_access: true,
            ..AppSettings::default()
        };
        store.save(&settings).unwrap();
        let loaded = store.load().unwrap();
        assert!(!loaded.sign_in_access, "1.3.2 allowed this");
        assert!(loaded.sign_in_copies, "the service still has to be told");

        settings.unattended_password = Some(PasswordVerifier::create("long enough pw").unwrap());
        store.save(&settings).unwrap();
        let loaded = store.load().unwrap();
        assert!(loaded.sign_in_access && loaded.sign_in_copies);
    }

    /// What 1.4.0 writes when everything is ticked.
    fn settings_from_before_sound(password: &str) -> AppSettings {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let file =
            format!(r#"{{"unattended_permissions": 15, "unattended_password": {password}}}"#);
        std::fs::write(&path, file).unwrap();
        SettingsStore::new(path).load().unwrap()
    }

    #[test]
    fn a_password_from_before_sound_does_not_let_anyone_hear() {
        let password = PasswordVerifier::create("long enough pw").unwrap();
        let password = serde_json::to_string(&password).unwrap();
        let settings = settings_from_before_sound(&password);
        assert!(settings.unattended_password.is_some());
        assert!(settings.sound_enabled);
        assert!(!settings.unattended_permissions.allows(Permission::Sound));
    }

    #[test]
    fn a_first_password_after_an_update_offers_to_hear() {
        let settings = settings_from_before_sound("null");
        assert!(settings.unattended_permissions.allows(Permission::Sound));
    }

    #[test]
    fn hearing_that_was_not_ticked_stays_so() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let rights = PermissionSet::usual().without(Permission::Sound);
        let settings = AppSettings {
            unattended_permissions: rights,
            ..AppSettings::default()
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load().unwrap().unattended_permissions, rights);
    }

    #[test]
    fn unknown_or_missing_fields_use_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, br#"{"port": 5000, "future_field": true}"#).unwrap();
        let settings = SettingsStore::new(path).load().unwrap();
        assert_eq!(settings.port, 5000);
        assert!(settings.hosting_enabled);
        assert!(settings.show_other_pointer, "1.4.0 always showed it");
    }
}
