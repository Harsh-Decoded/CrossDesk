//! The files of a pretended phone, as Kotlin or Swift would read and write them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crossdesk_ffi::*;

#[derive(Default)]
pub struct TextClipboard(Mutex<Option<String>>);

impl ClipboardBridge for TextClipboard {
    fn read_text(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
    fn write_text(&self, text: String) {
        *self.0.lock().unwrap() = Some(text);
    }
}

/// A picture that the person chose.
pub struct Photo {
    bytes: Vec<u8>,
    pub is_let_go: AtomicBool,
}

impl Photo {
    pub fn new(bytes: &[u8]) -> Arc<Self> {
        Arc::new(Self {
            bytes: bytes.to_vec(),
            is_let_go: AtomicBool::new(false),
        })
    }

    pub fn chosen(self: &Arc<Self>, name: &str) -> ChosenFile {
        ChosenFile {
            name: name.to_owned(),
            size: self.bytes.len() as u64,
            modified: None,
            contents: self.clone(),
        }
    }
}

impl ChosenContents for Photo {
    fn read(&self, start: u64, length: u32) -> Option<Vec<u8>> {
        assert!(!self.is_let_go.load(Ordering::SeqCst));
        let bytes = self.bytes.iter().skip(start as usize);
        Some(bytes.take(length as usize).copied().collect())
    }
    fn let_go(&self) {
        assert!(!self.is_let_go.swap(true, Ordering::SeqCst), "twice");
    }
}

/// Holds calls up for as long as a test wants.
#[derive(Default)]
pub struct Door {
    state: Mutex<DoorState>,
    changed: Condvar,
}

#[derive(Default)]
struct DoorState {
    is_shut: bool,
    is_somebody_waiting: bool,
}

impl Door {
    pub fn shut(&self) {
        self.state.lock().unwrap().is_shut = true;
    }

    pub fn open(&self) {
        self.state.lock().unwrap().is_shut = false;
        self.changed.notify_all();
    }

    /// Until a call stands before the shut door.
    pub fn wait_for_somebody(&self) {
        let state = self.state.lock().unwrap();
        let nobody = |state: &mut DoorState| !state.is_somebody_waiting;
        drop(self.changed.wait_while(state, nobody).unwrap());
    }

    fn pass(&self) {
        let mut state = self.state.lock().unwrap();
        state.is_somebody_waiting = state.is_shut;
        self.changed.notify_all();
        let mut state = self
            .changed
            .wait_while(state, |state| state.is_shut)
            .unwrap();
        state.is_somebody_waiting = false;
    }
}

/// The Downloads of the system. The person sees only what is complete. A name that is taken gets a
/// number.
#[derive(Clone, Default)]
pub struct Downloads {
    pub complete: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    /// How many files are there that the person does not see.
    pub hidden: Arc<Mutex<u32>>,
    pub is_full: Arc<AtomicBool>,
    /// While a call to write was still running.
    pub is_discarded_too_early: Arc<AtomicBool>,
    pub at_write: Arc<Door>,
    pub at_finish: Arc<Door>,
    pub at_new_folder: Arc<Door>,
    folders: Arc<Mutex<BTreeSet<String>>>,
    folder: String,
}

impl Downloads {
    pub fn names(&self) -> Vec<String> {
        self.complete.lock().unwrap().keys().cloned().collect()
    }

    fn free_name(&self, name: &str, is_taken: impl Fn(&str) -> bool) -> String {
        let numbered = (2..).map(|number| format!("{}{name} ({number})", self.folder));
        let mut names = std::iter::once(format!("{}{name}", self.folder)).chain(numbered);
        names.find(|name| !is_taken(name)).unwrap()
    }
}

impl PhoneDownloads for Downloads {
    fn begin(&self, name: String) -> Result<Arc<dyn PhoneDownload>, PhoneError> {
        *self.hidden.lock().unwrap() += 1;
        Ok(Arc::new(Download {
            name,
            downloads: self.clone(),
            bytes: Mutex::default(),
        }))
    }
    fn new_folder(&self, name: String) -> Result<PhoneFolder, PhoneError> {
        self.at_new_folder.pass();
        let mut folders = self.folders.lock().unwrap();
        let place = self.free_name(&name, |name| folders.contains(name));
        folders.insert(place.clone());
        let folder = Self {
            folder: format!("{place}/"),
            ..self.clone()
        };
        Ok(PhoneFolder {
            downloads: Arc::new(folder),
            place,
        })
    }
}

struct Download {
    name: String,
    downloads: Downloads,
    bytes: Mutex<Vec<u8>>,
}

impl PhoneDownload for Download {
    fn write(&self, piece: Vec<u8>) -> Result<(), PhoneError> {
        if self.downloads.is_full.load(Ordering::SeqCst) {
            let reason = "no space left".to_owned();
            return Err(PhoneError::Failed { reason });
        }
        let mut bytes = self.bytes.try_lock().expect("one call after the other");
        self.downloads.at_write.pass();
        bytes.extend(piece);
        Ok(())
    }
    fn finish(&self) -> Result<String, PhoneError> {
        self.downloads.at_finish.pass();
        let bytes = std::mem::take(&mut *self.bytes.lock().unwrap());
        let mut complete = self.downloads.complete.lock().unwrap();
        let place = self
            .downloads
            .free_name(&self.name, |name| complete.contains_key(name));
        complete.insert(place.clone(), bytes);
        *self.downloads.hidden.lock().unwrap() -= 1;
        Ok(place)
    }
    fn discard(&self) {
        let is_written = self.bytes.try_lock().is_err();
        self.downloads
            .is_discarded_too_early
            .fetch_or(is_written, Ordering::SeqCst);
        *self.downloads.hidden.lock().unwrap() -= 1;
    }
}
