//! Files that the person chose on this phone.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::ports::{CopiedFileError, CopiedFileReader, CopiedFiles, PasteProblem};
use cdrp_domain::copied_files::{BadList, CopiedEntry, CopiedList, EntryKind};
use cdrp_domain::transfer::SafeFileName;

/// What is read at once.
const PIECE_BYTES: u32 = 256 * 1024;
/// A file from the internet can take a moment. The computer gives up after 30 seconds, and the
/// person should hear the reason before that.
const LIMIT: Duration = Duration::from_secs(20);

/// Reads a file with the means of the phone's system. Dropped when nobody needs it any more.
pub trait ChosenContents: Send + Sync {
    /// Up to `length` bytes from `start` on, fewer only at the end of the file. `None` if it cannot
    /// be read. This can take a while.
    fn read(&self, start: u64, length: u32) -> Option<Vec<u8>>;
}

pub struct ChosenFile {
    pub name: String,
    pub size: u64,
    /// Seconds since 1970.
    pub modified: Option<u64>,
    pub contents: Arc<dyn ChosenContents>,
}

impl std::fmt::Debug for ChosenFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChosenFile")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// All files of one choice.
pub(super) struct ChosenFiles {
    list: CopiedList,
    contents: Vec<Arc<dyn ChosenContents>>,
    reads: Arc<Reads>,
}

/// How reading went, by the places in the list.
#[derive(Default)]
struct Reads {
    /// The first file that could not be read.
    unreadable: OnceLock<usize>,
    /// Files that were read to their end.
    complete: Mutex<HashSet<usize>>,
}

impl ChosenFiles {
    pub fn new(files: Vec<ChosenFile>) -> Result<Self, PasteProblem> {
        let entries = files.iter().map(|file| CopiedEntry {
            name: SafeFileName::closest(&file.name).as_str().to_owned(),
            folder: None,
            kind: EntryKind::File { size: file.size },
            modified: file.modified,
        });
        let list = CopiedList::new(entries.collect()).map_err(|bad| match bad {
            BadList::TooMany => PasteProblem::TooMany,
            _ => PasteProblem::Unreadable,
        })?;
        Ok(Self {
            list,
            contents: files.into_iter().map(|file| file.contents).collect(),
            reads: Arc::default(),
        })
    }

    /// The name of a file that could not be read.
    pub fn unreadable(&self) -> Option<String> {
        let entry = self.list.entries().get(*self.reads.unreadable.get()?)?;
        Some(entry.name.clone())
    }

    /// Whether the computer has read every file to its end. Empty ones do not count: some programs
    /// do not open them.
    pub fn is_all_sent(&self) -> bool {
        let Ok(complete) = self.reads.complete.lock() else {
            return false;
        };
        let is_sent = |place| self.list.file_size(place) == Some(0) || complete.contains(&place);
        (0..self.contents.len()).all(is_sent)
    }
}

#[async_trait]
impl CopiedFiles for ChosenFiles {
    fn list(&self) -> &CopiedList {
        &self.list
    }

    async fn open(
        &self,
        place: usize,
        start: u64,
    ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
        let size = self.list.file_size(place);
        let contents = self.contents.get(place);
        let (size, contents) = size.zip(contents).ok_or(CopiedFileError::Unreadable)?;
        Ok(Box::new(ChosenReader {
            place,
            contents: Arc::clone(contents),
            position: start,
            size,
            is_over: false,
            reads: Arc::clone(&self.reads),
        }))
    }
}

struct ChosenReader {
    place: usize,
    contents: Arc<dyn ChosenContents>,
    position: u64,
    size: u64,
    /// Everything was read, and the file is not longer than it was.
    is_over: bool,
    reads: Arc<Reads>,
}

#[async_trait]
impl CopiedFileReader for ChosenReader {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
        if self.is_over {
            return Ok(None);
        }
        let left = self.size.saturating_sub(self.position);
        // One byte more than the file should have shows whether it has grown.
        let wanted = left.saturating_add(1).min(u64::from(PIECE_BYTES));
        let expected = left.min(wanted);
        let piece = self
            .read(u32::try_from(wanted).unwrap_or(PIECE_BYTES))
            .await;
        let Some(piece) = piece.filter(|piece| piece.len() as u64 == expected) else {
            // It is gone, or it is not the file any more that was chosen.
            let _ = self.reads.unreadable.set(self.place);
            return Err(CopiedFileError::Unreadable);
        };
        self.position += expected;
        if wanted > left {
            self.is_over = true;
            if let Ok(mut complete) = self.reads.complete.lock() {
                complete.insert(self.place);
            }
        }
        Ok(Some(piece).filter(|piece| !piece.is_empty()))
    }
}

impl ChosenReader {
    async fn read(&self, length: u32) -> Option<Vec<u8>> {
        let (contents, start) = (Arc::clone(&self.contents), self.position);
        let reading = tokio::task::spawn_blocking(move || contents.read(start, length));
        tokio::time::timeout(LIMIT, reading).await.ok()?.ok()?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of which only the first `there` bytes can be read.
    struct Contents {
        there: u64,
    }

    impl ChosenContents for Contents {
        fn read(&self, start: u64, length: u32) -> Option<Vec<u8>> {
            let end = (start + u64::from(length)).min(self.there);
            Some((start..end).map(|byte| byte as u8).collect())
        }
    }

    fn chosen(name: &str, size: u64, there: u64) -> ChosenFile {
        ChosenFile {
            name: name.to_owned(),
            size,
            modified: None,
            contents: Arc::new(Contents { there }),
        }
    }

    async fn read(files: &ChosenFiles, place: usize, start: u64) -> Result<u64, CopiedFileError> {
        let mut reader = files.open(place, start).await?;
        let mut bytes = 0;
        while let Some(piece) = reader.next().await? {
            assert!(!piece.is_empty());
            bytes += piece.len() as u64;
        }
        Ok(bytes)
    }

    #[tokio::test]
    async fn a_file_is_read_from_any_place_to_its_end() {
        let size = u64::from(PIECE_BYTES) * 2 + 5;
        let empty = chosen("empty.txt", 0, 0);
        let files = ChosenFiles::new(vec![chosen("film.mp4", size, size), empty]).unwrap();
        assert_eq!(read(&files, 0, size - 7).await, Ok(7));
        assert!(files.is_all_sent(), "from any place to the end is enough");
        assert_eq!(read(&files, 0, 0).await, Ok(size));
        assert_eq!(read(&files, 0, size).await, Ok(0));
        assert_eq!(read(&files, 1, 0).await, Ok(0));
        assert_eq!(read(&files, 2, 0).await, Err(CopiedFileError::Unreadable));
        assert_eq!(files.unreadable(), None);
    }

    #[tokio::test]
    async fn a_file_that_became_shorter_has_a_name() {
        let files = [chosen("a.jpg", 10, 10), chosen("b.jpg", 10, 9)];
        let files = ChosenFiles::new(files.into()).unwrap();
        assert_eq!(read(&files, 0, 0).await, Ok(10));
        assert_eq!(read(&files, 1, 0).await, Err(CopiedFileError::Unreadable));
        assert_eq!(files.unreadable().as_deref(), Some("b.jpg"));
        assert!(!files.is_all_sent());
    }

    #[tokio::test]
    async fn a_file_that_has_grown_is_not_the_one_that_was_chosen() {
        for size in [0, 10, u64::from(PIECE_BYTES)] {
            let grown = chosen("notes.txt", size, size + 1);
            let files = ChosenFiles::new(vec![grown]).unwrap();
            assert_eq!(read(&files, 0, 0).await, Err(CopiedFileError::Unreadable));
            assert_eq!(files.unreadable().as_deref(), Some("notes.txt"));
        }
    }

    #[test]
    fn names_are_safe_on_every_computer() {
        let files = [chosen("Bill 12:30?.pdf", 1, 1), chosen("../con", 1, 1)];
        let files = ChosenFiles::new(files.into()).unwrap();
        let names = files.list.entries().iter().map(|entry| &entry.name);
        assert_eq!(names.collect::<Vec<_>>(), ["Bill 1230.pdf", "_con"]);
    }
}
