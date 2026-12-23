//! Finds everything that belongs to a copy.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use cdrp_application::ports::ListError;
use cdrp_domain::copied_files::{BadList, CopiedEntry, EntryKind, MAX_COPIED_ENTRIES};

use super::on_disk::OnDisk;

pub(super) struct Found {
    pub(super) entry: CopiedEntry,
    pub(super) path: PathBuf,
    pub(super) on_disk: OnDisk,
}

/// The copied files and folders, and after them what is in the folders.
///
/// Links and the like are left out. If anything else cannot be looked at, nothing is copied:
/// otherwise a part of a folder would be missing, and nobody would know.
pub(super) fn find(paths: &[PathBuf]) -> Result<Vec<Found>, ListError> {
    let mut found = look_up_all(paths.iter().cloned().map(Ok), None, MAX_COPIED_ENTRIES)?;
    // What is in a folder goes to the end, so this gets to the folders in the folders as well.
    let mut place = 0;
    while let Some(next) = found.get(place) {
        if matches!(next.on_disk, OnDisk::Folder) {
            let room = MAX_COPIED_ENTRIES.saturating_sub(found.len());
            let mut inside = look_up_all(paths_in(&next.path)?, Some(place), room)?;
            inside.sort_unstable_by(|one, other| one.entry.name.cmp(&other.entry.name));
            found.append(&mut inside);
        }
        place += 1;
    }
    Ok(found)
}

fn paths_in(folder: &Path) -> Result<impl Iterator<Item = io::Result<PathBuf>>, ListError> {
    let entries = unless_gone(fs::read_dir(folder))?;
    let entries = entries.into_iter().flatten();
    Ok(entries.map(|entry| entry.map(|entry| entry.path())))
}

/// Stops at the first one that cannot be looked at, and when there is more than there is room for.
fn look_up_all(
    paths: impl Iterator<Item = io::Result<PathBuf>>,
    folder: Option<usize>,
    room: usize,
) -> Result<Vec<Found>, ListError> {
    let mut found = Vec::new();
    for path in paths {
        let path = path.map_err(|_| ListError::Unreadable)?;
        let Some(one) = look_up(&path, folder)? else {
            continue;
        };
        if found.len() == room {
            return Err(BadList::TooMany.into());
        }
        found.push(one);
    }
    Ok(found)
}

/// `None` for what is not copied, and for what is gone.
fn look_up(path: &Path, folder: Option<usize>) -> Result<Option<Found>, ListError> {
    let (Some(name), Some(parent)) = (path.file_name(), path.parent()) else {
        return Ok(None);
    };
    // Without a slash at the end: with one, the system looks at what a link leads to.
    let path = parent.join(name);
    // Not what the folder says about its files: on Windows that can be out of date.
    let Some(metadata) = unless_gone(fs::symlink_metadata(&path))? else {
        return Ok(None);
    };
    let Some(on_disk) = OnDisk::of(&metadata) else {
        return Ok(None);
    };
    let modified = metadata.modified().ok();
    let entry = CopiedEntry {
        // Old files can have names that are not text. What is not gets a sign of its own.
        name: name.to_string_lossy().into_owned(),
        folder,
        kind: match on_disk {
            OnDisk::Folder => EntryKind::Folder,
            OnDisk::File(identity) => EntryKind::File {
                size: identity.size(),
            },
        },
        modified: modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|since| since.as_secs()),
    };
    Ok(Some(Found {
        entry,
        path,
        on_disk,
    }))
}

/// Files come and go. Only another reason why something cannot be read is a problem.
fn unless_gone<T>(result: io::Result<T>) -> Result<Option<T>, ListError> {
    match result {
        Ok(there) => Ok(Some(there)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(ListError::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_the_first_one_that_is_too_many() {
        let folder = tempfile::tempdir().unwrap();
        let mut looked_at = 0;
        let endless = std::iter::repeat_with(|| {
            looked_at += 1;
            Ok(folder.path().to_path_buf())
        });
        let result = look_up_all(endless, None, 3);
        assert_eq!(result.err(), Some(ListError::Bad(BadList::TooMany)));
        assert_eq!(looked_at, 4);
    }

    /// A drive that is gone can answer with errors for ever.
    #[test]
    fn stops_at_the_first_error() {
        let endless = std::iter::repeat_with(|| Err(ErrorKind::Other.into()));
        let result = look_up_all(endless, None, 3);
        assert_eq!(result.err(), Some(ListError::Unreadable));
    }
}
