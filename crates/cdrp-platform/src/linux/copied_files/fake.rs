//! Files of another device that exist only in memory.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use cdrp_application::ports::{CopiedFileError, CopiedFileReader, CopiedFiles};
use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};
use tokio::sync::Notify;

/// The other device sends no more than this at once.
const PIECE: usize = 10_000;

/// Seconds since 1970.
pub(super) const MODIFIED: u64 = 1_700_000_000;

#[derive(Clone)]
pub(super) enum Content {
    Folder,
    File(Vec<u8>),
    Trouble(Trouble, Vec<u8>),
}

/// What happens when the contents have come up to this place.
#[derive(Clone, Copy)]
pub(super) enum Trouble {
    ErrorAt(usize),
    /// Until the test wakes the other device up.
    SilenceAt(usize),
}

pub(super) struct FakeFiles {
    list: CopiedList,
    contents: Vec<Content>,
    opened: Mutex<Vec<(usize, u64)>>,
    silence: Arc<Silence>,
}

#[derive(Default)]
struct Silence {
    begins: Notify,
    ends: Notify,
}

impl FakeFiles {
    /// Names, the places of their folders and contents.
    pub fn new(entries: Vec<(&str, Option<usize>, Content)>) -> Arc<Self> {
        let entry = |(name, folder, content): &(&str, Option<usize>, Content)| CopiedEntry {
            name: (*name).to_owned(),
            folder: *folder,
            kind: match content {
                Content::Folder => EntryKind::Folder,
                Content::File(bytes) | Content::Trouble(_, bytes) => EntryKind::File {
                    size: bytes.len() as u64,
                },
            },
            modified: Some(MODIFIED),
        };
        Arc::new(Self {
            list: CopiedList::new(entries.iter().map(entry).collect()).unwrap(),
            contents: entries.into_iter().map(|(_, _, content)| content).collect(),
            opened: Mutex::default(),
            silence: Arc::default(),
        })
    }

    pub fn one(content: Content) -> Arc<Self> {
        Self::new(vec![("one.bin", None, content)])
    }

    /// Which files were opened, and at which place.
    pub fn opened(&self) -> Vec<(usize, u64)> {
        self.opened.lock().unwrap().clone()
    }

    /// Waits until a program asks for what does not come.
    pub async fn falls_silent(&self) {
        self.silence.begins.notified().await;
    }

    pub fn wake_up(&self) {
        self.silence.ends.notify_one();
    }
}

#[async_trait]
impl CopiedFiles for FakeFiles {
    fn list(&self) -> &CopiedList {
        &self.list
    }

    async fn open(
        &self,
        place: usize,
        start: u64,
    ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
        self.opened.lock().unwrap().push((place, start));
        let (trouble, bytes) = match self.contents[place].clone() {
            Content::Folder => return Err(CopiedFileError::Unreadable),
            Content::File(bytes) => (None, bytes),
            Content::Trouble(trouble, bytes) => (Some(trouble), bytes),
        };
        Ok(Box::new(FakeReader {
            bytes,
            position: usize::try_from(start).unwrap(),
            trouble,
            silence: self.silence.clone(),
        }))
    }
}

struct FakeReader {
    bytes: Vec<u8>,
    position: usize,
    trouble: Option<Trouble>,
    silence: Arc<Silence>,
}

#[async_trait]
impl CopiedFileReader for FakeReader {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
        let mut end = self.bytes.len();
        match self.trouble {
            Some(Trouble::ErrorAt(place)) if place <= self.position => {
                return Err(CopiedFileError::Changed);
            }
            Some(Trouble::SilenceAt(place)) if place <= self.position => {
                self.silence.begins.notify_one();
                self.silence.ends.notified().await;
                self.trouble = None;
            }
            Some(Trouble::ErrorAt(place) | Trouble::SilenceAt(place)) => end = place,
            None => {}
        }
        let end = end.min(self.position + PIECE);
        let piece = self.bytes[self.position..end].to_vec();
        self.position = end;
        Ok((!piece.is_empty()).then_some(piece))
    }
}
