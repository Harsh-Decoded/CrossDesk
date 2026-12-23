//! Trusted devices saved as JSON.

use std::path::PathBuf;

use cdrp_application::ports::{StorageError, TrustStore};
use cdrp_domain::{DeviceFingerprint, TrustedDevice};

use crate::json_file::JsonList;

#[derive(Debug)]
pub struct JsonTrustStore {
    devices: JsonList<TrustedDevice>,
}

impl JsonTrustStore {
    pub fn open(path: PathBuf) -> Result<Self, StorageError> {
        let devices = JsonList::open(path)?;
        Ok(Self { devices })
    }
}

impl TrustStore for JsonTrustStore {
    fn find(&self, fingerprint: &DeviceFingerprint) -> Option<TrustedDevice> {
        self.devices.find(|d| d.device.fingerprint == *fingerprint)
    }

    fn list(&self) -> Vec<TrustedDevice> {
        self.devices.all()
    }

    fn add(&self, device: TrustedDevice) -> Result<(), StorageError> {
        self.devices.update(|devices| {
            devices.retain(|d| d.device.fingerprint != device.device.fingerprint);
            devices.push(device);
        })
    }

    fn remove(&self, fingerprint: &DeviceFingerprint) -> Result<bool, StorageError> {
        self.devices.update(|devices| {
            let before = devices.len();
            devices.retain(|d| d.device.fingerprint != *fingerprint);
            devices.len() != before
        })
    }

    fn mark_seen(&self, fingerprint: &DeviceFingerprint, unix_time: u64) {
        let result = self.devices.update(|devices| {
            for device in devices
                .iter_mut()
                .filter(|d| d.device.fingerprint == *fingerprint)
            {
                device.last_seen_unix = Some(unix_time);
            }
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not update last-seen time");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{DeviceInfo, DeviceName, PermissionSet, Platform};

    fn device(byte: u8) -> TrustedDevice {
        TrustedDevice {
            device: DeviceInfo {
                fingerprint: DeviceFingerprint::from_bytes([byte; 32]),
                name: DeviceName::new("Laptop").unwrap(),
                platform: Platform::Linux,
            },
            permissions: PermissionSet::all(),
            added_at_unix: 1,
            last_seen_unix: None,
        }
    }

    #[test]
    fn add_find_remove_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trusted.json");
        let store = JsonTrustStore::open(path.clone()).unwrap();
        store.add(device(1)).unwrap();
        store.add(device(2)).unwrap();
        store.mark_seen(&DeviceFingerprint::from_bytes([1; 32]), 99);

        let reopened = JsonTrustStore::open(path).unwrap();
        let found = reopened
            .find(&DeviceFingerprint::from_bytes([1; 32]))
            .unwrap();
        assert_eq!(found.last_seen_unix, Some(99));
        assert_eq!(reopened.list().len(), 2);

        assert!(
            reopened
                .remove(&DeviceFingerprint::from_bytes([1; 32]))
                .unwrap()
        );
        assert!(
            !reopened
                .remove(&DeviceFingerprint::from_bytes([1; 32]))
                .unwrap()
        );
        assert!(
            reopened
                .find(&DeviceFingerprint::from_bytes([1; 32]))
                .is_none()
        );
    }

    /// Version 1.3.2 took such a name.
    #[test]
    fn a_name_that_is_not_accepted_any_more_does_not_hide_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trusted.json");
        let store = JsonTrustStore::open(path.clone()).unwrap();
        store.add(device(1)).unwrap();
        let stored = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, stored.replace("Laptop", "\u{3164}")).unwrap();

        let reopened = JsonTrustStore::open(path).unwrap();
        assert_eq!(reopened.list()[0].device.name.as_str(), "Unknown device");
    }

    #[test]
    fn adding_twice_replaces_entry() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonTrustStore::open(dir.path().join("t.json")).unwrap();
        store.add(device(1)).unwrap();
        let mut changed = device(1);
        changed.permissions = PermissionSet::view_only();
        store.add(changed).unwrap();
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.list()[0].permissions, PermissionSet::view_only());
    }
}
