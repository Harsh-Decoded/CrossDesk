//! Copying files on one device and pasting them on another one.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use cdrp_domain::copied_files::{BadList, CopiedList};
use thiserror::Error;

use super::SystemError;

/// Why a file cannot be read, or no longer.
#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum CopiedFileError {
    #[error("it is not the file any more that was copied")]
    Changed,
    #[error("somebody stopped it, or it is not allowed any more")]
    Stopped,
    #[error("the other device sends nothing")]
    Silent,
    #[error("it cannot be read")]
    Unreadable,
}

/// Copied files, here or on the other device. Their contents are read when somebody pastes them.
#[async_trait]
pub trait CopiedFiles: Send + Sync {
    fn list(&self) -> &CopiedList;
    /// Starts to read the file at `place` in the list, from the byte `start` on.
    async fn open(
        &self,
        place: usize,
        start: u64,
    ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError>;
    /// Nothing of them can be read any more.
    fn is_over(&self) -> bool {
        false
    }
}

#[async_trait]
pub trait CopiedFileReader: Send {
    /// The next piece, never an empty one.
    ///
    /// `None` after the last one, and only if all of it was the file that is in the list.
    async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError>;
}

/// What somebody copied on this device last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedHere {
    /// Another number for every copy, also when the same files are copied again.
    pub copy: u64,
    /// The files and folders themselves, without what is in the folders. A phone knows no paths: it
    /// finds the files by the number.
    pub paths: Vec<PathBuf>,
}

/// The part of the clipboard that holds files.
pub trait FileClipboardPort: Send + Sync {
    /// The files on the clipboard. `None` when something else is there, and also when they came
    /// from another device through CrossDesk: those are not passed on.
    fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError>;

    /// Puts files of another device on the clipboard of this one.
    fn offer(&self, files: Arc<dyn CopiedFiles>) -> Result<Box<dyn OfferedFiles>, SystemError>;

    /// The screen of this device is locked, so nobody here sees what happens.
    fn is_locked(&self) -> bool;

    /// On a phone, files do not take the place of copied text: the clipboard there has only text.
    fn is_apart_from_text(&self) -> bool {
        false
    }
}

/// Files of another device that can be pasted here.
///
/// Dropping it takes them off the clipboard and ends every paste of them.
pub trait OfferedFiles: Send + Sync {
    /// Whether they are what somebody would paste now.
    fn is_on_clipboard(&self) -> bool;

    /// Takes them off the clipboard, unless something newer is there. A paste goes on.
    fn withdraw(&self);
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ListError {
    #[error(transparent)]
    Bad(#[from] BadList),
    /// Only links and the like, or files that are gone.
    #[error("nothing that can be copied")]
    Nothing,
    /// Without it, the copy would have a gap that nobody notices.
    #[error("something in a folder cannot be read")]
    Unreadable,
}

/// Reads the files of this device.
pub trait LocalFilesPort: Send + Sync {
    /// Looks up everything in the folders, too. Links are left out. This can take a while.
    fn list(&self, copied: &CopiedHere) -> Result<Arc<dyn CopiedFiles>, ListError>;
}

/// What a device needs to copy and paste files.
#[derive(Clone)]
pub struct CopiedFilesPorts {
    pub clipboard: Arc<dyn FileClipboardPort>,
    pub local: Arc<dyn LocalFilesPort>,
}

impl std::fmt::Debug for CopiedFilesPorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CopiedFilesPorts").finish_non_exhaustive()
    }
}
