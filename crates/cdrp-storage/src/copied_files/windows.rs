//! How Windows tells files apart and opens them.

use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// Names and values as in the documentation of `CreateFileW` and of the file attributes.
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

/// What tells a file from others, and from itself after somebody wrote into it.
///
/// The standard library does not give out the number that Windows has for each file, so a file with
/// the same size and the same times counts as the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Identity {
    size: u64,
    created: u64,
    written: u64,
}

impl Identity {
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            size: metadata.file_size(),
            created: metadata.creation_time(),
            written: metadata.last_write_time(),
        }
    }

    pub(super) const fn size(&self) -> u64 {
        self.size
    }

    pub(super) fn is_still(&self, now: &Self) -> bool {
        self == now
    }
}

/// Links and junctions. Files in OneDrive have a mark that is almost the same, but they are where they
/// seem to be.
pub(super) fn is_link(metadata: &Metadata) -> bool {
    metadata.is_symlink()
}

/// Opens a link itself and not what it leads to. Other programs can go on writing to the file and
/// deleting it: that is how the standard library opens every file.
pub(super) fn open_without_following(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = file.metadata()?;
    let is_marked = metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    if is_marked && !is_link(&metadata) {
        // OneDrive may still have to fetch the contents, and does so for a file that is opened in
        // the normal way. The caller checks once more that it is the right one.
        return File::open(path);
    }
    Ok(file)
}
