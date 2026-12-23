//! A copied file that a program on this device has open while it pastes.

use std::sync::Arc;

use crate::ports::{CopiedFileError, CopiedFileReader, CopiedFiles};

/// Programs read at any place they like. The contents come in one go from the last jump on.
pub struct OpenFile {
    files: Arc<dyn CopiedFiles>,
    place: usize,
    size: u64,
    reading: Option<Reading>,
}

struct Reading {
    reader: Box<dyn CopiedFileReader>,
    /// Arrived, but not asked for yet.
    waiting: Vec<u8>,
    /// Where `waiting` begins in the file.
    position: u64,
}

impl std::fmt::Debug for OpenFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenFile")
            .field("place", &self.place)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl OpenFile {
    /// `None` if there is no file at this place of the list.
    pub fn new(files: Arc<dyn CopiedFiles>, place: usize) -> Option<Self> {
        let size = files.list().file_size(place)?;
        Some(Self {
            files,
            place,
            size,
            reading: None,
        })
    }

    pub const fn size(&self) -> u64 {
        self.size
    }

    /// The bytes from `start` on. There are fewer than `length` only at the end of the file: a file
    /// manager takes a short answer for the end, and would keep half a file without a word.
    pub async fn read(&mut self, start: u64, length: usize) -> Result<Vec<u8>, CopiedFileError> {
        if self.size == 0 {
            return self.check_empty_file().await;
        }
        let end = start.saturating_add(length as u64).min(self.size);
        if start >= end {
            return Ok(Vec::new());
        }
        let result = self.read_until(start, end).await;
        if result.is_err() {
            self.reading = None;
        }
        result
    }

    /// Somebody can have written into it since it was copied.
    async fn check_empty_file(&mut self) -> Result<Vec<u8>, CopiedFileError> {
        let mut reader = self.files.open(self.place, 0).await?;
        match reader.next().await? {
            None => Ok(Vec::new()),
            Some(_) => Err(CopiedFileError::Changed),
        }
    }

    async fn read_until(&mut self, start: u64, end: u64) -> Result<Vec<u8>, CopiedFileError> {
        let reading = match self.reading.take() {
            Some(reading) if reading.position == start => reading,
            // The old one ends before the new one begins.
            other => {
                drop(other);
                Reading {
                    reader: self.files.open(self.place, start).await?,
                    waiting: Vec::new(),
                    position: start,
                }
            }
        };
        let reading = self.reading.insert(reading);
        let wanted = usize::try_from(end - start).map_err(|_| CopiedFileError::Unreadable)?;
        while reading.waiting.len() < wanted {
            let piece = reading.reader.next().await?;
            // It ends earlier than the list says.
            let piece = piece.ok_or(CopiedFileError::Changed)?;
            reading.waiting.extend_from_slice(&piece);
        }
        if end == self.size {
            // Only the end tells whether it was one and the same file all the time.
            let rest = reading.reader.next().await?;
            if rest.is_some() || reading.waiting.len() > wanted {
                return Err(CopiedFileError::Changed);
            }
        }
        let later = reading.waiting.split_off(wanted);
        let bytes = std::mem::replace(&mut reading.waiting, later);
        reading.position = end;
        if end == self.size {
            self.reading = None;
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};

    use super::*;

    const CONTENT: &[u8] = b"0123456789";

    /// One file that arrives in pieces of three bytes.
    struct Fake {
        list: CopiedList,
        end: Result<(), CopiedFileError>,
        opened_at: Mutex<Vec<u64>>,
    }

    struct Pieces {
        rest: Vec<u8>,
        end: Result<(), CopiedFileError>,
    }

    #[async_trait]
    impl CopiedFiles for Fake {
        fn list(&self) -> &CopiedList {
            &self.list
        }

        async fn open(
            &self,
            _place: usize,
            start: u64,
        ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
            self.opened_at.lock().unwrap().push(start);
            Ok(Box::new(Pieces {
                rest: CONTENT[usize::try_from(start).unwrap()..].to_vec(),
                end: self.end,
            }))
        }
    }

    #[async_trait]
    impl CopiedFileReader for Pieces {
        async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
            if self.rest.is_empty() {
                return self.end.map(|()| None);
            }
            let later = self.rest.split_off(self.rest.len().min(3));
            Ok(Some(std::mem::replace(&mut self.rest, later)))
        }
    }

    fn open(size: u64, end: Result<(), CopiedFileError>) -> (Arc<Fake>, OpenFile) {
        let entry = CopiedEntry {
            name: "a.txt".to_owned(),
            folder: None,
            kind: EntryKind::File { size },
            modified: None,
        };
        let fake = Arc::new(Fake {
            list: CopiedList::new(vec![entry]).unwrap(),
            end,
            opened_at: Mutex::default(),
        });
        let file = OpenFile::new(fake.clone(), 0).unwrap();
        (fake, file)
    }

    #[tokio::test]
    async fn reads_on_without_opening_it_again() {
        let (fake, mut file) = open(10, Ok(()));
        assert_eq!(file.read(0, 4).await.unwrap(), b"0123");
        assert_eq!(file.read(4, 4).await.unwrap(), b"4567");
        assert_eq!(file.read(8, 4).await.unwrap(), b"89");
        assert_eq!(file.read(10, 4).await.unwrap(), b"");
        assert_eq!(*fake.opened_at.lock().unwrap(), [0]);
    }

    #[tokio::test]
    async fn a_jump_opens_it_again() {
        let (fake, mut file) = open(10, Ok(()));
        assert_eq!(file.read(8, 9).await.unwrap(), b"89");
        assert_eq!(file.read(0, 2).await.unwrap(), b"01");
        assert_eq!(file.read(5, 1).await.unwrap(), b"5");
        assert_eq!(*fake.opened_at.lock().unwrap(), [8, 0, 5]);
    }

    #[tokio::test]
    async fn never_gives_less_than_promised() {
        let (_, mut longer_in_the_list) = open(12, Ok(()));
        assert_eq!(longer_in_the_list.read(0, 10).await.unwrap(), CONTENT);
        let end = longer_in_the_list.read(10, 9).await;
        assert_eq!(end, Err(CopiedFileError::Changed));

        let (_, mut shorter_in_the_list) = open(7, Ok(()));
        let end = shorter_in_the_list.read(0, 7).await;
        assert_eq!(end, Err(CopiedFileError::Changed));
    }

    #[tokio::test]
    async fn an_empty_file_is_looked_at_too() {
        let (_, mut has_contents_now) = open(0, Ok(()));
        let end = has_contents_now.read(0, 10).await;
        assert_eq!(end, Err(CopiedFileError::Changed));
    }

    #[tokio::test]
    async fn the_last_bytes_come_only_with_a_good_end() {
        let (_, mut file) = open(10, Err(CopiedFileError::Changed));
        assert_eq!(file.read(0, 9).await.unwrap(), b"012345678");
        assert_eq!(file.read(9, 1).await, Err(CopiedFileError::Changed));
    }
}
