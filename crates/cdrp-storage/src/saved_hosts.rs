//! The viewer's address book. The saved fingerprint pins each host's identity.

use std::path::PathBuf;
use std::sync::Mutex;

use cdrp_application::ports::StorageError;
use cdrp_domain::{DeviceFingerprint, Platform};
use cdrp_presentation::SavedDevice;
use serde::{Deserialize, Serialize};

use crate::json_file::{read_json, write_json};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedHost {
    pub name: String,
    pub address: String,
    pub fingerprint: DeviceFingerprint,
    pub platform: Platform,
    pub last_connected_unix: u64,
}

impl From<SavedHost> for SavedDevice {
    fn from(host: SavedHost) -> Self {
        Self {
            name: host.name,
            address: host.address,
            fingerprint: host.fingerprint,
            platform: host.platform,
            last_connected_unix: host.last_connected_unix,
        }
    }
}

#[derive(Debug)]
pub struct SavedHostStore {
    path: PathBuf,
    hosts: Mutex<Vec<SavedHost>>,
}

impl SavedHostStore {
    pub fn open(path: PathBuf) -> Result<Self, StorageError> {
        let hosts = read_json(&path)?.unwrap_or_default();
        Ok(Self {
            path,
            hosts: Mutex::new(hosts),
        })
    }

    pub fn list(&self) -> Vec<SavedHost> {
        let mut hosts = self.hosts.lock().map(|h| h.clone()).unwrap_or_default();
        hosts.sort_by_key(|h| std::cmp::Reverse(h.last_connected_unix));
        hosts
    }

    pub fn find(&self, fingerprint: &DeviceFingerprint) -> Option<SavedHost> {
        let hosts = self.hosts.lock().ok()?;
        hosts
            .iter()
            .find(|h| h.fingerprint == *fingerprint)
            .cloned()
    }

    /// Adds or refreshes a host, matched by fingerprint.
    pub fn upsert(&self, host: SavedHost) -> Result<(), StorageError> {
        self.update(|hosts| {
            hosts.retain(|h| h.fingerprint != host.fingerprint);
            hosts.push(host);
        })
    }

    pub fn remove(&self, fingerprint: &DeviceFingerprint) -> Result<(), StorageError> {
        self.update(|hosts| hosts.retain(|h| h.fingerprint != *fingerprint))
    }

    fn update(&self, change: impl FnOnce(&mut Vec<SavedHost>)) -> Result<(), StorageError> {
        let mut hosts = self
            .hosts
            .lock()
            .map_err(|_| StorageError::Io("saved hosts lock poisoned".to_owned()))?;
        change(&mut hosts);
        write_json(&self.path, &*hosts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(byte: u8, time: u64) -> SavedHost {
        SavedHost {
            name: format!("host {byte}"),
            address: format!("10.0.0.{byte}:46464"),
            fingerprint: DeviceFingerprint::from_bytes([byte; 32]),
            platform: Platform::Windows,
            last_connected_unix: time,
        }
    }

    #[test]
    fn upsert_list_remove() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hosts.json");
        let store = SavedHostStore::open(path.clone()).unwrap();
        store.upsert(host(1, 10)).unwrap();
        store.upsert(host(2, 20)).unwrap();
        store.upsert(host(1, 30)).unwrap();

        let reopened = SavedHostStore::open(path).unwrap();
        let hosts = reopened.list();
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].last_connected_unix, 30);

        reopened
            .remove(&DeviceFingerprint::from_bytes([1; 32]))
            .unwrap();
        assert!(
            reopened
                .find(&DeviceFingerprint::from_bytes([1; 32]))
                .is_none()
        );
    }
}
