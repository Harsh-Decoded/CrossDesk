//! Files of another device that behave as a test wants.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::ports::{CopiedFileError, CopiedFileReader, CopiedFiles};
use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};
use tokio::sync::watch;

const PIECE: usize = 64 * 1024;

/// The time of every file: 2026-12-10, 12:34:56 UTC.
pub const MODIFIED: u64 = 1_796_906_096;

/// What happens after half of the file.
#[derive(Clone, Copy)]
pub enum Content {
    Good(usize),
    Fails(usize, CopiedFileError),
    /// Nothing comes until `go_on`.
    Waits(usize),
}

impl Content {
    const fn size(self) -> usize {
        match self {
            Self::Good(size) | Self::Fails(size, _) | Self::Waits(size) => size,
        }
    }
}

pub fn file(name: &str, folder: Option<usize>, content: Content) -> (CopiedEntry, Content) {
    let size = content.size() as u64;
    let entry = CopiedEntry {
        name: name.to_owned(),
        folder,
        kind: EntryKind::File { size },
        modified: Some(MODIFIED),
    };
    (entry, content)
}

pub fn folder(name: &str, folder: Option<usize>) -> (CopiedEntry, Content) {
    let (mut entry, content) = file(name, folder, Content::Good(0));
    entry.kind = EntryKind::Folder;
    (entry, content)
}

pub struct FakeFiles {
    list: CopiedList,
    contents: Vec<Content>,
    opened: AtomicUsize,
    somebody_waits: mpsc::Sender<()>,
    waiting: Mutex<mpsc::Receiver<()>>,
    may_go_on: watch::Sender<bool>,
}

struct Reader {
    content: Content,
    bytes: Vec<u8>,
    next: usize,
    somebody_waits: mpsc::Sender<()>,
    may_go_on: watch::Receiver<bool>,
}

impl FakeFiles {
    pub fn new(entries: Vec<(CopiedEntry, Content)>) -> Arc<Self> {
        let (entries, contents) = entries.into_iter().unzip();
        let (somebody_waits, waiting) = mpsc::channel();
        Arc::new(Self {
            list: CopiedList::new(entries).unwrap(),
            contents,
            opened: AtomicUsize::new(0),
            somebody_waits,
            waiting: Mutex::new(waiting),
            may_go_on: watch::Sender::new(false),
        })
    }

    /// How often a file was opened.
    pub fn opened(&self) -> usize {
        self.opened.load(Ordering::SeqCst)
    }

    /// Another content for every file, and nothing in it comes twice at the same distance.
    pub fn content(&self, place: usize) -> Vec<u8> {
        let byte = |at: usize| (at.wrapping_mul(31) ^ (at >> 13) ^ place) as u8;
        (0..self.contents[place].size()).map(byte).collect()
    }

    pub fn until_somebody_waits(&self) {
        let waiting = self.waiting.lock().unwrap();
        waiting.recv_timeout(Duration::from_secs(20)).unwrap();
    }

    pub fn go_on(&self) {
        self.may_go_on.send_replace(true);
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
        self.opened.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Reader {
            content: self.contents[place],
            bytes: self.content(place),
            next: usize::try_from(start).unwrap(),
            somebody_waits: self.somebody_waits.clone(),
            may_go_on: self.may_go_on.subscribe(),
        }))
    }
}

#[async_trait]
impl CopiedFileReader for Reader {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
        if self.next >= self.bytes.len() / 2 {
            match self.content {
                Content::Good(_) => {}
                Content::Fails(_, error) => return Err(error),
                Content::Waits(_) => {
                    if !*self.may_go_on.borrow() {
                        self.somebody_waits.send(()).unwrap();
                    }
                    self.may_go_on.wait_for(|may| *may).await.unwrap();
                }
            }
        }
        let end = self.bytes.len().min(self.next + PIECE);
        let piece = self.bytes[self.next..end].to_vec();
        self.next = end;
        Ok((!piece.is_empty()).then_some(piece))
    }
}
