//! Strongly typed identifiers.

use std::fmt;
use std::str::FromStr;

use data_encoding::BASE32_NOPAD;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// SHA-256 of a device's public key. This is the cryptographic identity of a device.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DeviceFingerprint([u8; 32]);

#[derive(Debug, Error, PartialEq, Eq)]
#[error("fingerprint must be 64 hex characters")]
pub struct InvalidFingerprint;

impl DeviceFingerprint {
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    /// Short, human-friendly ID shown in the UI.
    pub fn device_id(&self) -> DeviceId {
        DeviceId::from_fingerprint(self)
    }
}

impl FromStr for DeviceFingerprint {
    type Err = InvalidFingerprint;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let bytes = hex::decode(value).map_err(|_| InvalidFingerprint)?;
        let array: [u8; 32] = bytes.try_into().map_err(|_| InvalidFingerprint)?;
        Ok(Self(array))
    }
}

impl fmt::Display for DeviceFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for DeviceFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceFingerprint({})", self.device_id())
    }
}

/// Display ID like `K7QM-2XAD-4FTR`, derived from the first 60 bits of the fingerprint.
///
/// Used for humans only. Security decisions always use the full [`DeviceFingerprint`].
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceId(String);

impl DeviceId {
    const GROUP_LEN: usize = 4;
    const GROUPS: usize = 3;

    fn from_fingerprint(fingerprint: &DeviceFingerprint) -> Self {
        let encoded = BASE32_NOPAD.encode(fingerprint.as_bytes());
        let groups: Vec<String> = encoded
            .chars()
            .take(Self::GROUP_LEN * Self::GROUPS)
            .collect::<Vec<char>>()
            .chunks(Self::GROUP_LEN)
            .map(|chunk| chunk.iter().collect())
            .collect();
        Self(groups.join("-"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceId({})", self.0)
    }
}

/// Unique ID of one remote session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(Uuid);

impl SessionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for SessionId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Unique ID of one file transfer inside a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransferId(Uuid);

impl TransferId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for TransferId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for TransferId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_round_trips_through_hex() {
        let fingerprint = DeviceFingerprint::from_bytes([7; 32]);
        let parsed: DeviceFingerprint = fingerprint.to_hex().parse().unwrap();
        assert_eq!(parsed, fingerprint);
    }

    #[test]
    fn fingerprint_rejects_bad_hex() {
        assert!("zz".parse::<DeviceFingerprint>().is_err());
        assert!("abcd".parse::<DeviceFingerprint>().is_err());
    }

    #[test]
    fn device_id_has_three_groups_of_four() {
        let id = DeviceFingerprint::from_bytes([42; 32]).device_id();
        let groups: Vec<&str> = id.as_str().split('-').collect();
        assert_eq!(groups.len(), 3);
        assert!(groups.iter().all(|group| group.len() == 4));
    }

    #[test]
    fn different_fingerprints_give_different_ids() {
        let first = DeviceFingerprint::from_bytes([1; 32]).device_id();
        let second = DeviceFingerprint::from_bytes([2; 32]).device_id();
        assert_ne!(first, second);
    }
}
