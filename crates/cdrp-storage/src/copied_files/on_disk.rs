//! What is at a path now, and whether it is still what was there when somebody copied it.

use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cdrp_application::ports::CopiedFileError;

use super::system::{self, Identity};

#[derive(Debug, Clone, Copy)]
pub(super) enum OnDisk {
    Folder,
    File(Identity),
}

impl OnDisk {
    /// `None` for links, pipes, devices and everything else that is not copied.
    pub(super) fn of(metadata: &Metadata) -> Option<Self> {
        if system::is_link(metadata) {
            None
        } else if metadata.is_dir() {
            Some(Self::Folder)
        } else if metadata.is_file() {
            Some(Self::File(Identity::of(metadata)))
        } else {
            None
        }
    }
}

/// A file as it was when the list was made.
#[derive(Debug, Clone)]
pub(super) struct ListedFile {
    pub(super) path: PathBuf,
    pub(super) identity: Identity,
    /// How many folders above it were copied together with it.
    pub(super) folders: usize,
}

impl ListedFile {
    /// Opens the file, unless something else is in its place by now.
    pub(super) fn open(&self) -> Result<File, CopiedFileError> {
        self.check_folders()?;
        let file = system::open_without_following(&self.path).map_err(|_| self.why_not())?;
        self.check(&file)?;
        Ok(file)
    }

    /// Looks at the open file and not at its path, where another one can be by now.
    pub(super) fn check(&self, file: &File) -> Result<(), CopiedFileError> {
        let now = file.metadata().map_err(|error| reason(&error))?;
        if self.is_still(OnDisk::of(&now)) {
            Ok(())
        } else {
            Err(CopiedFileError::Changed)
        }
    }

    fn is_still(&self, now: Option<OnDisk>) -> bool {
        matches!(now, Some(OnDisk::File(now)) if self.identity.is_still(&now))
    }

    /// Opening a file refuses a link only in the last part of the path. The folders that were copied
    /// with it were no links either, so none of them may be one now.
    fn check_folders(&self) -> Result<(), CopiedFileError> {
        for folder in self.path.ancestors().skip(1).take(self.folders) {
            if !matches!(look_at(folder)?, Some(OnDisk::Folder)) {
                return Err(CopiedFileError::Changed);
            }
        }
        Ok(())
    }

    /// If the file is still there as it was, it can only be the system that does not allow it.
    fn why_not(&self) -> CopiedFileError {
        match look_at(&self.path) {
            Ok(now) if self.is_still(now) => CopiedFileError::Unreadable,
            Ok(_) => CopiedFileError::Changed,
            Err(error) => error,
        }
    }
}

fn look_at(path: &Path) -> Result<Option<OnDisk>, CopiedFileError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| reason(&error))?;
    Ok(OnDisk::of(&metadata))
}

fn reason(error: &io::Error) -> CopiedFileError {
    match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => CopiedFileError::Changed,
        _ => CopiedFileError::Unreadable,
    }
}
