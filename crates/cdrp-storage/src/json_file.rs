//! Crash-safe JSON files readable only by the current user.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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

/// A list that lives in a JSON file.
#[derive(Debug)]
pub(crate) struct JsonList<T> {
    path: PathBuf,
    items: Mutex<Vec<T>>,
}

impl<T: Clone + Serialize + DeserializeOwned> JsonList<T> {
    pub(crate) fn open(path: PathBuf) -> Result<Self, StorageError> {
        let items = read_json(&path)?.unwrap_or_default();
        Ok(Self {
            path,
            items: Mutex::new(items),
        })
    }

    pub(crate) fn all(&self) -> Vec<T> {
        self.items.lock().map(|i| i.clone()).unwrap_or_default()
    }

    pub(crate) fn find(&self, matches: impl Fn(&T) -> bool) -> Option<T> {
        let items = self.items.lock().ok()?;
        items.iter().find(|item| matches(item)).cloned()
    }

    /// Changes the list and the file. If the file cannot be written, the list stays as it was: what
    /// this device shows and does must be the same after a restart, and a second try must really
    /// try again.
    pub(crate) fn update<R>(
        &self,
        change: impl FnOnce(&mut Vec<T>) -> R,
    ) -> Result<R, StorageError> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| io_error("the lock of this list is poisoned"))?;
        let mut changed = items.clone();
        let result = change(&mut changed);
        write_json(&self.path, &changed)?;
        *items = changed;
        Ok(result)
    }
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

    #[test]
    fn a_change_that_cannot_be_written_does_not_happen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("list.json");
        let list = JsonList::open(path.clone()).unwrap();
        list.update(|items| items.push(1)).unwrap();

        // A folder in place of the file: writing fails.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(list.update(|items| items.push(2)).is_err());
        assert_eq!(list.all(), [1]);

        fs::remove_dir(&path).unwrap();
        list.update(|items| items.push(2)).unwrap();
        assert_eq!(JsonList::<u32>::open(path).unwrap().all(), [1, 2]);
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
