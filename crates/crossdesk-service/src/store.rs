//! The files the sign-in screen host works from: copies of the app's settings, device key
//! and trusted-device list.
//!
//! They live in the service account's own data folder. On Windows that is inside the
//! SYSTEM profile, which only SYSTEM and administrators can open, so the device key is
//! not readable by other users of the PC.

use std::path::{Path, PathBuf};

use cdrp_domain::TrustedDevice;
use cdrp_storage::{AppPaths, AppSettings, identity_from_bytes, write_private};

const FOLDER: &str = "sign-in";

#[derive(Debug, Clone)]
pub struct MachineStore {
    paths: AppPaths,
}

fn failed(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(error)),
    }
}

impl MachineStore {
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            paths: AppPaths::in_folder(folder),
        }
    }

    /// The store of the account this program runs as (SYSTEM for the service).
    pub fn for_this_machine() -> Option<Self> {
        AppPaths::for_current_user().map(|paths| Self::in_folder(&paths.data_dir.join(FOLDER)))
    }

    pub fn folder(&self) -> &Path {
        &self.paths.data_dir
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    fn files(&self) -> [PathBuf; 3] {
        [
            self.paths.settings_file(),
            self.paths.device_key_file(),
            self.paths.trusted_devices_file(),
        ]
    }

    /// True when connecting before sign-in is switched on and its files are in place.
    pub fn is_set_up(&self) -> bool {
        self.paths.settings_file().exists() && self.paths.device_key_file().exists()
    }

    /// Checks the three files and stores them. Nothing is stored if one of them is bad.
    pub fn switch_on(
        &self,
        settings: &[u8],
        device_key: &[u8],
        trusted_devices: &[u8],
    ) -> Result<(), String> {
        let parsed: AppSettings = serde_json::from_slice(settings).map_err(failed)?;
        if !parsed.sign_in_access {
            return Err("these settings do not allow connecting before sign-in".to_owned());
        }
        identity_from_bytes(device_key).map_err(failed)?;
        // The app has no trusted-devices file until the first device is trusted.
        let trusted_devices = if trusted_devices.is_empty() {
            b"[]"
        } else {
            trusted_devices
        };
        serde_json::from_slice::<Vec<TrustedDevice>>(trusted_devices).map_err(failed)?;

        let [settings_file, key_file, trusted_file] = self.files();
        write_private(&key_file, device_key).map_err(failed)?;
        write_private(&trusted_file, trusted_devices).map_err(failed)?;
        // Last: the settings file is what switches the feature on.
        write_private(&settings_file, settings).map_err(failed)
    }

    pub fn switch_off(&self) -> Result<(), String> {
        // The settings file first, so a half-removed store counts as switched off.
        self.files().iter().try_for_each(|file| remove(file))
    }
}

#[cfg(target_os = "windows")]
impl cdrp_platform::SignInAccess for MachineStore {
    fn is_set_up(&self) -> bool {
        Self::is_set_up(self)
    }

    fn save(&self, files: Option<cdrp_platform::SignInFiles>) -> Result<(), String> {
        match files {
            Some(files) => {
                self.switch_on(&files.settings, &files.device_key, &files.trusted_devices)
            }
            None => self.switch_off(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use cdrp_security::DeviceIdentity;

    use super::*;

    fn settings(sign_in_access: bool) -> Vec<u8> {
        let settings = AppSettings {
            sign_in_access,
            ..AppSettings::default()
        };
        serde_json::to_vec(&settings).unwrap()
    }

    fn device_key() -> Vec<u8> {
        DeviceIdentity::generate()
            .unwrap()
            .private_key_pkcs8()
            .to_vec()
    }

    #[test]
    fn switching_on_and_off() {
        let folder = tempfile::tempdir().unwrap();
        let store = MachineStore::in_folder(folder.path());
        assert!(!store.is_set_up());

        store
            .switch_on(&settings(true), &device_key(), b"")
            .unwrap();
        assert!(store.is_set_up());
        let trusted = std::fs::read(store.paths().trusted_devices_file()).unwrap();
        assert_eq!(trusted, b"[]");

        store.switch_off().unwrap();
        assert!(!store.is_set_up());
        // Switching off twice is fine.
        store.switch_off().unwrap();
    }

    #[test]
    fn bad_files_are_refused_and_nothing_is_stored() {
        let folder = tempfile::tempdir().unwrap();
        let store = MachineStore::in_folder(folder.path());
        let key = device_key();

        assert!(store.switch_on(&settings(false), &key, b"").is_err());
        assert!(store.switch_on(b"not json", &key, b"").is_err());
        assert!(store.switch_on(&settings(true), b"garbage", b"").is_err());
        assert!(store.switch_on(&settings(true), &key, b"{}").is_err());
        assert!(!store.is_set_up());
        assert!(!store.paths().device_key_file().exists());
    }
}
