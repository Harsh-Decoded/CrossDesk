//! Loads this device's key, creating it on first run.

use std::fs;
use std::path::Path;

use cdrp_application::ports::StorageError;
use cdrp_security::DeviceIdentity;

use crate::json_file::{io_error, write_private};

pub(crate) const KEY_FILE: &str = "device.key";

/// Reads a device key made earlier. Never creates one.
pub fn identity_from_bytes(bytes: &[u8]) -> Result<DeviceIdentity, StorageError> {
    DeviceIdentity::from_pkcs8(bytes).map_err(|error| StorageError::Corrupt(error.to_string()))
}

pub fn load_or_create_identity(data_dir: &Path) -> Result<DeviceIdentity, StorageError> {
    let path = data_dir.join(KEY_FILE);
    match fs::read(&path) {
        Ok(bytes) => identity_from_bytes(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let identity =
                DeviceIdentity::generate().map_err(|error| StorageError::Io(error.to_string()))?;
            write_private(&path, identity.private_key_pkcs8())?;
            Ok(identity)
        }
        Err(error) => Err(io_error(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_created_once_and_reused() {
        let dir = tempfile::tempdir().unwrap();
        let first = load_or_create_identity(dir.path()).unwrap();
        let second = load_or_create_identity(dir.path()).unwrap();
        assert_eq!(first.fingerprint(), second.fingerprint());
    }

    #[test]
    fn corrupt_key_is_not_silently_replaced() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(KEY_FILE), b"garbage").unwrap();
        assert!(matches!(
            load_or_create_identity(dir.path()),
            Err(StorageError::Corrupt(_))
        ));
    }
}
