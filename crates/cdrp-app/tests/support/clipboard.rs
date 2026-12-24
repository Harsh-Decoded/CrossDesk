//! The clipboard of a pretended computer: files in its folder are copied, and those of another
//! device are pasted.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cdrp_application::copied_files::OpenFile;
use cdrp_application::ports::{
    ClipboardPort, CopiedFileError, CopiedFiles, CopiedHere, FileClipboardPort, OfferedFiles,
    SystemError,
};

/// What a file manager asks for at once.
const READ: usize = 128 * 1024;

#[derive(Default)]
pub struct Clipboard {
    there: Arc<Mutex<There>>,
    copies: AtomicU64,
    is_locked: AtomicBool,
}

#[derive(Default)]
enum There {
    #[default]
    Nothing,
    Text(String),
    CopiedHere(CopiedHere),
    FromAnotherDevice(u64, Arc<dyn CopiedFiles>),
}

impl Clipboard {
    fn next_number(&self) -> u64 {
        self.copies.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Somebody presses Ctrl+C on files.
    pub fn copy(&self, paths: Vec<PathBuf>) {
        let copy = self.next_number();
        *self.there.lock().unwrap() = There::CopiedHere(CopiedHere { copy, paths });
    }

    /// The lock screen of the computer is on, or off again.
    pub fn lock(&self, is_locked: bool) {
        self.is_locked.store(is_locked, Ordering::SeqCst);
    }

    pub fn copy_text(&self, text: &str) {
        *self.there.lock().unwrap() = There::Text(text.to_owned());
    }

    pub fn text(&self) -> Option<String> {
        self.read_text().unwrap()
    }

    /// The names of what somebody would paste here.
    pub fn offered(&self) -> Vec<String> {
        let files = self.other_ones();
        let entries = files.iter().flat_map(|files| files.list().entries());
        entries.map(|entry| entry.name.clone()).collect()
    }

    pub fn other_ones(&self) -> Option<Arc<dyn CopiedFiles>> {
        match &*self.there.lock().unwrap() {
            There::FromAnotherDevice(_, files) => Some(Arc::clone(files)),
            _ => None,
        }
    }

    /// Somebody presses Ctrl+V. Every file with its contents.
    pub async fn paste(&self) -> Result<Vec<Vec<u8>>, CopiedFileError> {
        let files = self.other_ones().expect("nothing to paste");
        let mut contents = Vec::new();
        for place in 0..files.list().entries().len() {
            let mut file = OpenFile::new(Arc::clone(&files), place).unwrap();
            let mut bytes = Vec::new();
            loop {
                let more = file.read(bytes.len() as u64, READ).await?;
                if more.is_empty() {
                    break;
                }
                bytes.extend(more);
            }
            contents.push(bytes);
        }
        Ok(contents)
    }
}

impl ClipboardPort for Clipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        Ok(match &*self.there.lock().unwrap() {
            There::Text(text) => Some(text.clone()),
            _ => None,
        })
    }

    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        self.copy_text(text);
        Ok(())
    }
}

impl FileClipboardPort for Clipboard {
    fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError> {
        Ok(match &*self.there.lock().unwrap() {
            There::CopiedHere(copied) => Some(copied.clone()),
            _ => None,
        })
    }

    fn offer(&self, files: Arc<dyn CopiedFiles>) -> Result<Box<dyn OfferedFiles>, SystemError> {
        let number = self.next_number();
        *self.there.lock().unwrap() = There::FromAnotherDevice(number, files);
        Ok(Box::new(Offered {
            number,
            there: Arc::clone(&self.there),
        }))
    }

    fn is_locked(&self) -> bool {
        self.is_locked.load(Ordering::SeqCst)
    }
}

struct Offered {
    number: u64,
    there: Arc<Mutex<There>>,
}

impl Offered {
    fn is_there(&self, there: &There) -> bool {
        matches!(there, There::FromAnotherDevice(number, _) if *number == self.number)
    }
}

impl OfferedFiles for Offered {
    fn is_on_clipboard(&self) -> bool {
        self.is_there(&self.there.lock().unwrap())
    }

    /// In one step: otherwise it could take away something newer that came in between.
    fn withdraw(&self) {
        let mut there = self.there.lock().unwrap();
        if self.is_there(&there) {
            *there = There::Nothing;
        }
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        self.withdraw();
    }
}
