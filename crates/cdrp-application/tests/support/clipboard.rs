//! A clipboard in memory, the files that somebody copied to it, and somebody who pastes.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use cdrp_application::copied_files::OpenFile;
use cdrp_application::ports::*;
use cdrp_domain::copied_files::{BadList, CopiedEntry, CopiedList, EntryKind};

/// What one read of a disk gives.
const PIECE: u64 = 1000;
/// What a file manager asks for at once.
const READ: usize = 3000;

#[derive(Default)]
pub struct MemoryClipboard {
    pub text: Mutex<Option<String>>,
    /// Paths of copied files that were seen as text beside the files, as on GNOME.
    seen_paths: Mutex<Option<String>>,
    pub reads: AtomicU64,
    pub is_locked: AtomicBool,
    /// Another program has the clipboard open, so nobody can look which files are there.
    pub is_busy: AtomicBool,
    /// Copied files are on a drive that does not answer as long as this is set.
    pub is_slow: AtomicBool,
    /// It is a phone: copied files leave the text on the clipboard as it is.
    pub is_phone: AtomicBool,
    files: Arc<Mutex<FilesThere>>,
    copies: AtomicU64,
    /// Everything that was ever copied here, by its made-up path.
    disk: Mutex<Vec<(PathBuf, Copy)>>,
}

#[derive(Default)]
enum FilesThere {
    #[default]
    None,
    CopiedHere(CopiedHere),
    FromAnotherDevice {
        number: u64,
        files: Arc<dyn CopiedFiles>,
    },
}

#[derive(Clone)]
enum Copy {
    Files(Arc<MemoryFiles>),
    TooMany,
    OnlyLinks,
    LockedFolder,
}

impl MemoryClipboard {
    pub fn ports(self: &Arc<Self>) -> CopiedFilesPorts {
        CopiedFilesPorts {
            clipboard: self.clone(),
            local: self.clone(),
        }
    }

    /// Somebody copies text.
    pub fn write_text_for_test(&self, text: &str) {
        *self.files.lock().unwrap() = FilesThere::None;
        *self.text.lock().unwrap() = Some(text.to_owned());
    }

    /// Somebody copies files.
    pub fn copy_files(&self, files: &[FakeFile]) -> Arc<MemoryFiles> {
        let files = Arc::new(MemoryFiles::new(files));
        self.copy(Copy::Files(files.clone()));
        files
    }

    pub fn copy_too_many_files(&self) {
        self.copy(Copy::TooMany);
    }

    pub fn copy_only_links(&self) {
        self.copy(Copy::OnlyLinks);
    }

    /// With a folder in it that the person may not open.
    pub fn copy_a_locked_folder(&self) {
        self.copy(Copy::LockedFolder);
    }

    fn copy(&self, what: Copy) {
        let mut disk = self.disk.lock().unwrap();
        let path = PathBuf::from(format!("/copy {}", disk.len()));
        disk.push((path, what));
        drop(disk);
        self.copy_again();
    }

    /// Somebody presses Ctrl+C on the same files once more.
    pub fn copy_again(&self) {
        let (path, _) = self.disk.lock().unwrap().last().unwrap().clone();
        self.replace_text();
        *self.files.lock().unwrap() = FilesThere::CopiedHere(CopiedHere {
            copy: self.next_number(),
            paths: vec![path],
        });
    }

    /// Files take the place of the text.
    fn replace_text(&self) {
        if !self.is_apart_from_text() {
            *self.text.lock().unwrap() = None;
        }
    }

    /// The files leave the clipboard of a phone, because the person does not need them any more.
    pub fn close_files(&self) {
        *self.files.lock().unwrap() = FilesThere::None;
    }

    /// The files leave the clipboard. GNOME keeps the text of the copy: the paths.
    pub fn close_file_manager(&self) {
        let mut files = self.files.lock().unwrap();
        if let FilesThere::CopiedHere(copied) = &*files {
            *self.text.lock().unwrap() = Some(paths_as_text(copied));
            *files = FilesThere::None;
        }
    }

    fn next_number(&self) -> u64 {
        self.copies.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// The files of another device, if they can be pasted here.
    pub fn offered(&self) -> Option<Arc<dyn CopiedFiles>> {
        match &*self.files.lock().unwrap() {
            FilesThere::FromAnotherDevice { files, .. } => Some(files.clone()),
            _ => None,
        }
    }
}

fn paths_as_text(copied: &CopiedHere) -> String {
    let paths = copied.paths.iter().map(|path| path.to_str().unwrap());
    paths.collect::<Vec<_>>().join("\n")
}

impl ClipboardPort for MemoryClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.is_apart_from_text() {
            return Ok(self.text.lock().unwrap().clone());
        }
        let mut seen_paths = self.seen_paths.lock().unwrap();
        if let FilesThere::CopiedHere(copied) = &*self.files.lock().unwrap() {
            *seen_paths = Some(paths_as_text(copied));
            return Ok(None);
        }
        let text = self.text.lock().unwrap().clone();
        Ok(text.filter(|text| Some(text) != seen_paths.as_ref()))
    }
    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        self.write_text_for_test(text);
        Ok(())
    }
}

impl FileClipboardPort for MemoryClipboard {
    fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError> {
        if self.is_busy.load(Ordering::SeqCst) {
            return Err(SystemError::Other("somebody has it open".to_owned()));
        }
        Ok(match &*self.files.lock().unwrap() {
            FilesThere::CopiedHere(copied) => Some(copied.clone()),
            _ => None,
        })
    }

    fn offer(&self, files: Arc<dyn CopiedFiles>) -> Result<Box<dyn OfferedFiles>, SystemError> {
        let number = self.next_number();
        self.replace_text();
        *self.files.lock().unwrap() = FilesThere::FromAnotherDevice { number, files };
        Ok(Box::new(Offered {
            number,
            clipboard: self.files.clone(),
        }))
    }

    fn is_locked(&self) -> bool {
        self.is_locked.load(Ordering::SeqCst)
    }

    fn is_apart_from_text(&self) -> bool {
        self.is_phone.load(Ordering::SeqCst)
    }
}

struct Offered {
    number: u64,
    clipboard: Arc<Mutex<FilesThere>>,
}

impl Offered {
    fn is_there(&self, there: &FilesThere) -> bool {
        matches!(there, FilesThere::FromAnotherDevice { number, .. } if *number == self.number)
    }
}

impl OfferedFiles for Offered {
    fn is_on_clipboard(&self) -> bool {
        self.is_there(&self.clipboard.lock().unwrap())
    }

    fn withdraw(&self) {
        let mut there = self.clipboard.lock().unwrap();
        if self.is_there(&there) {
            *there = FilesThere::None;
        }
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        self.withdraw();
    }
}

impl LocalFilesPort for MemoryClipboard {
    fn list(&self, copy: &CopiedHere) -> Result<Arc<dyn CopiedFiles>, ListError> {
        while self.is_slow.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let disk = self.disk.lock().unwrap();
        let copied = |path: &Path| disk.iter().find(|(there, _)| there == path);
        match &copied(copy.paths.first().unwrap()).unwrap().1 {
            Copy::Files(files) => Ok(files.clone()),
            Copy::TooMany => Err(ListError::Bad(BadList::TooMany)),
            Copy::OnlyLinks => Err(ListError::Nothing),
            Copy::LockedFolder => Err(ListError::Unreadable),
        }
    }
}

// ---------- files ----------

#[derive(Clone)]
pub struct FakeFile {
    entry: CopiedEntry,
    /// What is wrong with it, and from which byte on.
    trouble: Option<(u64, Trouble)>,
}

#[derive(Clone, Copy)]
enum Trouble {
    Changed,
    Unreadable,
    /// Only at the first try.
    UnreadableOnce,
    /// A disk or a network drive that never answers.
    Silent,
}

pub fn file(name: &str, size: u64) -> FakeFile {
    FakeFile {
        entry: CopiedEntry {
            name: name.to_owned(),
            folder: None,
            kind: EntryKind::File { size },
            modified: Some(1_700_000_000),
        },
        trouble: None,
    }
}

pub fn folder(name: &str) -> FakeFile {
    let mut folder = file(name, 0);
    folder.entry.kind = EntryKind::Folder;
    folder
}

impl FakeFile {
    pub const fn within(mut self, folder: usize) -> Self {
        self.entry.folder = Some(folder);
        self
    }
    pub const fn changed_from(mut self, byte: u64) -> Self {
        self.trouble = Some((byte, Trouble::Changed));
        self
    }
    pub const fn unreadable_from(mut self, byte: u64) -> Self {
        self.trouble = Some((byte, Trouble::Unreadable));
        self
    }
    pub const fn unreadable_once(mut self) -> Self {
        self.trouble = Some((0, Trouble::UnreadableOnce));
        self
    }
    pub const fn silent_from(mut self, byte: u64) -> Self {
        self.trouble = Some((byte, Trouble::Silent));
        self
    }
}

/// Files with made-up contents.
pub struct MemoryFiles {
    list: CopiedList,
    trouble: Vec<Option<(u64, Trouble)>>,
    /// How often one of them was opened.
    pub opened: AtomicUsize,
}

impl MemoryFiles {
    fn new(files: &[FakeFile]) -> Self {
        let entries = files.iter().map(|file| file.entry.clone()).collect();
        Self {
            list: CopiedList::new(entries).unwrap(),
            trouble: files.iter().map(|file| file.trouble).collect(),
            opened: AtomicUsize::new(0),
        }
    }

    pub fn opened(&self) -> usize {
        self.opened.load(Ordering::SeqCst)
    }

    pub fn contents(&self, place: usize) -> Vec<u8> {
        contents(place, 0, self.list.file_size(place).unwrap())
    }
}

/// Different in every file, and at every place for a long way.
fn contents(place: usize, start: u64, end: u64) -> Vec<u8> {
    let byte = |position: u64| (position ^ (position >> 8) ^ (place as u64 * 37)) as u8;
    (start..end).map(byte).collect()
}

#[async_trait]
impl CopiedFiles for MemoryFiles {
    fn list(&self) -> &CopiedList {
        &self.list
    }
    async fn open(
        &self,
        place: usize,
        start: u64,
    ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
        let is_first = self.opened.fetch_add(1, Ordering::SeqCst) == 0;
        Ok(Box::new(MemoryFile {
            place,
            position: start,
            size: self.list.file_size(place).unwrap(),
            trouble: self.trouble[place]
                .filter(|(_, what)| is_first || !matches!(what, Trouble::UnreadableOnce)),
        }))
    }
}

struct MemoryFile {
    place: usize,
    position: u64,
    size: u64,
    trouble: Option<(u64, Trouble)>,
}

#[async_trait]
impl CopiedFileReader for MemoryFile {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
        let end = (self.position + PIECE).min(self.size);
        match self.trouble {
            Some((from, trouble)) if self.position >= from => match trouble {
                Trouble::Changed => return Err(CopiedFileError::Changed),
                Trouble::Unreadable | Trouble::UnreadableOnce => {
                    return Err(CopiedFileError::Unreadable);
                }
                Trouble::Silent => std::future::pending().await,
            },
            _ => {}
        }
        let piece = contents(self.place, self.position, end);
        self.position = end;
        Ok(Some(piece).filter(|piece| !piece.is_empty()))
    }
}

// ---------- somebody who pastes ----------

/// Reads one file from its first to its last byte, as a file manager does.
pub async fn paste_file(
    files: &Arc<dyn CopiedFiles>,
    place: usize,
) -> Result<Vec<u8>, CopiedFileError> {
    let mut file = OpenFile::new(files.clone(), place).unwrap();
    let mut bytes = Vec::new();
    loop {
        let more = file.read(bytes.len() as u64, READ).await?;
        if more.is_empty() {
            return Ok(bytes);
        }
        bytes.extend(more);
    }
}

/// The contents of all files, one after the other. Folders have none.
pub async fn paste(files: &Arc<dyn CopiedFiles>) -> Result<Vec<Vec<u8>>, CopiedFileError> {
    let mut contents = Vec::new();
    for place in 0..files.list().entries().len() {
        contents.push(match files.list().file_size(place) {
            Some(_) => paste_file(files, place).await?,
            None => Vec::new(),
        });
    }
    Ok(contents)
}
