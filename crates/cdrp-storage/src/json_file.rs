//! Crash-safe JSON files readable only by the current user.

use std::fs;
use std::io::Write;
use std::path::Path;

use cdrp_application::ports::StorageError;
use serde::Serialize;
use serde::de::DeserializeOwned;

pub(crate) fn io_error(error: impl std::fmt::Display) -> StorageError {
    StorageError::Io(error.to_string())
}

/// Reads a JSON file. Returns `Ok(None)` if it does not exist yet.
pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StorageError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| StorageError::Corrupt(format!("{}: {error}", path.display()))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error(error)),
    }
}

/// Writes to a temporary file first and renames it, so a crash never leaves half a file.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let bytes = serde_json::to_vec_pretty(value).map_err(io_error)?;
    write_private(path, &bytes)
}

/// Writes a file that only its owner may read, replacing it in one step.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let directory = path
        .parent()
        .ok_or_else(|| StorageError::Io("path has no parent folder".to_owned()))?;
    fs::create_dir_all(directory).map_err(io_error)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(io_error)?;
    restrict_to_owner(temporary.path())?;
    temporary.write_all(bytes).map_err(io_error)?;
    temporary.as_file().sync_all().map_err(io_error)?;
    temporary.persist(path).map_err(io_error)?;
    Ok(())
}

#[cfg(unix)]
pub(crate) fn restrict_to_owner(path: &Path) -> Result<(), StorageError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(io_error)
}

// shortcut: Windows relies on the per-user AppData ACL; tighten with an explicit DACL if files move to shared folders.
#[cfg(not(unix))]
pub(crate) fn restrict_to_owner(_path: &Path) -> Result<(), StorageError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_reads_as_none() {
        let dir = tempfile::tempdir().unwrap();
        let value: Option<Vec<u32>> = read_json(&dir.path().join("none.json")).unwrap();
        assert!(value.is_none());
    }

    #[test]
    fn round_trips_and_creates_folders() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("data.json");
        write_json(&path, &vec![1, 2, 3]).unwrap();
        let value: Option<Vec<u32>> = read_json(&path).unwrap();
        assert_eq!(value, Some(vec![1, 2, 3]));
    }

    #[test]
    fn corrupt_file_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        fs::write(&path, b"{not json").unwrap();
        let result: Result<Option<Vec<u32>>, _> = read_json(&path);
        assert!(matches!(result, Err(StorageError::Corrupt(_))));
    }

    #[cfg(unix)]
    #[test]
    fn files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret.json");
        write_json(&path, &"x").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
