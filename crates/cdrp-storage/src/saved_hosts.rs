//! The viewer's address book. The saved fingerprint pins each host's identity.

use std::path::PathBuf;

use cdrp_application::ports::StorageError;
use cdrp_domain::{DeviceFingerprint, DeviceName, Platform};
use cdrp_presentation::SavedDevice;
use serde::{Deserialize, Deserializer, Serialize};

use crate::json_file::JsonList;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedHost {
    #[serde(deserialize_with = "readable_name")]
    pub name: String,
    pub address: String,
    pub fingerprint: DeviceFingerprint,
    pub platform: Platform,
    pub last_connected_unix: u64,
}

/// Earlier versions also saved names with hidden characters.
fn readable_name<'de, D: Deserializer<'de>>(stored: D) -> Result<String, D::Error> {
    DeviceName::deserialize(stored).map(String::from)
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
    hosts: JsonList<SavedHost>,
}

impl SavedHostStore {
    pub fn open(path: PathBuf) -> Result<Self, StorageError> {
        let hosts = JsonList::open(path)?;
        Ok(Self { hosts })
    }

    pub fn list(&self) -> Vec<SavedHost> {
        let mut hosts = self.hosts.all();
        hosts.sort_by_key(|h| std::cmp::Reverse(h.last_connected_unix));
        hosts
    }

    pub fn find(&self, fingerprint: &DeviceFingerprint) -> Option<SavedHost> {
        self.hosts.find(|h| h.fingerprint == *fingerprint)
    }

    /// Adds or refreshes a host, matched by fingerprint.
    pub fn upsert(&self, host: SavedHost) -> Result<(), StorageError> {
        self.hosts.update(|hosts| {
            hosts.retain(|h| h.fingerprint != host.fingerprint);
            hosts.push(host);
        })
    }

    pub fn remove(&self, fingerprint: &DeviceFingerprint) -> Result<(), StorageError> {
        self.hosts
            .update(|hosts| hosts.retain(|h| h.fingerprint != *fingerprint))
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
    fn hidden_characters_in_a_stored_name_are_not_shown() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hosts.json");
        let odd = SavedHost {
            name: "\u{202e}Front desk".to_owned(),
            ..host(1, 10)
        };
        SavedHostStore::open(path.clone())
            .unwrap()
            .upsert(odd)
            .unwrap();
        let reopened = SavedHostStore::open(path).unwrap();
        assert_eq!(reopened.list()[0].name, "Front desk");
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
