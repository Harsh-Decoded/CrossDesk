//! The files of this computer that somebody copies here to paste them on another one.

mod background;
mod on_disk;
mod reader;
mod walk;

#[cfg(unix)]
#[path = "unix.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use cdrp_application::ports::{
    CopiedFileError, CopiedFileReader, CopiedFiles, CopiedHere, ListError, LocalFilesPort,
};
use cdrp_domain::copied_files::CopiedList;

use on_disk::{ListedFile, OnDisk};
use reader::LocalFileReader;

/// Looks up copied files and folders on this computer.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalFiles;

impl LocalFilesPort for LocalFiles {
    fn list(&self, copied: &CopiedHere) -> Result<Arc<dyn CopiedFiles>, ListError> {
        let found = walk::find(&copied.paths)?;
        if found.is_empty() {
            return Err(ListError::Nothing);
        }
        let mut entries = Vec::with_capacity(found.len());
        let mut on_disk = Vec::with_capacity(found.len());
        for one in found {
            entries.push(one.entry);
            on_disk.push((one.path, one.on_disk));
        }
        let list = CopiedList::new(entries)?;
        Ok(Arc::new(ListedFiles { list, on_disk }))
    }
}

struct ListedFiles {
    list: CopiedList,
    /// Where each entry of the list is, and what was there when the list was made.
    on_disk: Vec<(PathBuf, OnDisk)>,
}

impl ListedFiles {
    /// `None` for a folder and for a place that is not in the list.
    fn file(&self, place: usize) -> Option<ListedFile> {
        let (path, OnDisk::File(identity)) = self.on_disk.get(place)? else {
            return None;
        };
        Some(ListedFile {
            path: path.clone(),
            identity: *identity,
            folders: self.list.path_of(place).len().saturating_sub(1),
        })
    }
}

#[async_trait]
impl CopiedFiles for ListedFiles {
    fn list(&self) -> &CopiedList {
        &self.list
    }

    async fn open(
        &self,
        place: usize,
        start: u64,
    ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
        let file = self.file(place).ok_or(CopiedFileError::Unreadable)?;
        Ok(Box::new(LocalFileReader::open(file, start).await?))
    }
}
