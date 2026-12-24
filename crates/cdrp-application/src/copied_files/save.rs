//! Saves files that were copied on the other device into the folder for received files. A phone
//! does this, because nothing else can paste them there.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use cdrp_domain::copied_files::{CopiedList, EntryKind};
use cdrp_domain::transfer::SafeFileName;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

use crate::ports::{CopiedFileError, CopiedFiles, DownloadStore, IncomingFile, StorageError};

/// Why not everything was saved. What was, stays.
#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum SaveError {
    #[error("somebody stopped it, or it is not allowed any more")]
    Stopped,
    #[error("the other device does not answer")]
    Silent,
    #[error("a file is not the one any more that was copied")]
    Changed,
    #[error("the file at place {0} of the list cannot be read there")]
    Unreadable(usize),
    #[error("a file cannot be written here")]
    CannotWrite,
}

/// What was saved until now. With it, another try goes on with the rest.
#[derive(Default)]
pub struct Saved {
    files: HashSet<usize>,
    folders: HashMap<usize, Arc<dyn DownloadStore>>,
    /// Where the things are that were copied themselves, without what is in the folders.
    paths: BTreeMap<usize, String>,
    bytes: Arc<AtomicU64>,
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saved")
            .field("files", &self.files.len())
            .field("folders", &self.folders.len())
            .finish()
    }
}

impl Saved {
    pub fn paths(&self) -> Vec<String> {
        self.paths.values().cloned().collect()
    }

    /// How much is here, with what there is of the file that is written now. It goes on counting.
    pub fn bytes(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.bytes)
    }

    pub fn has_all_of(&self, list: &CopiedList) -> bool {
        (0..list.entries().len()).all(|place| self.has(place))
    }

    pub fn bytes_left(&self, list: &CopiedList) -> u64 {
        let left = (0..list.entries().len()).filter(|place| !self.files.contains(place));
        left.filter_map(|place| list.file_size(place))
            .fold(0, u64::saturating_add)
    }

    /// The other device made the list `new` after `old`, with the same files. Those that have
    /// changed are saved again.
    pub fn go_on_with(&mut self, old: &CopiedList, new: &CopiedList) {
        self.files
            .retain(|place| old.entries().get(*place) == new.entries().get(*place));
        let bytes = new.size().saturating_sub(self.bytes_left(new));
        self.bytes.store(bytes, Ordering::Relaxed);
    }

    fn has(&self, place: usize) -> bool {
        self.files.contains(&place) || self.folders.contains_key(&place)
    }
}

/// Saves everything in the list that is not saved yet, one after the other, until `stop` is
/// cancelled.
///
/// A file that cannot be read does not keep the others from being saved.
pub async fn save(
    files: &dyn CopiedFiles,
    store: &Arc<dyn DownloadStore>,
    saved: &mut Saved,
    stop: &CancellationToken,
) -> Result<(), SaveError> {
    let mut saver = Saver {
        files,
        store,
        saved,
        stop,
    };
    let mut problem = None;
    for place in 0..files.list().entries().len() {
        match saver.save_one(place).await {
            Ok(()) => {}
            Err(error @ (SaveError::Changed | SaveError::Unreadable(_))) => {
                problem = problem.or(Some(error));
            }
            Err(error) => return Err(error),
        }
    }
    problem.map_or(Ok(()), Err)
}

struct Saver<'a> {
    files: &'a dyn CopiedFiles,
    store: &'a Arc<dyn DownloadStore>,
    saved: &'a mut Saved,
    stop: &'a CancellationToken,
}

impl Saver<'_> {
    async fn save_one(&mut self, place: usize) -> Result<(), SaveError> {
        let Some(entry) = self.files.list().entries().get(place) else {
            return Ok(());
        };
        if self.saved.has(place) {
            return Ok(());
        }
        if self.stop.is_cancelled() {
            return Err(SaveError::Stopped);
        }
        let store = match entry.folder {
            None => Some(self.store),
            Some(folder) => self.saved.folders.get(&folder),
        };
        let store = Arc::clone(store.ok_or(SaveError::CannotWrite)?);
        let name = SafeFileName::closest(&entry.name);
        let path = if entry.kind == EntryKind::Folder {
            let folder = store.new_folder(&name).await.map_err(cannot_write)?;
            self.saved.folders.insert(place, folder.store);
            folder.path
        } else {
            let path = self.save_file(place, store.as_ref(), &name).await?;
            self.saved.files.insert(place);
            path
        };
        if entry.folder.is_none() {
            self.saved.paths.insert(place, path);
        }
        Ok(())
    }

    /// However this ends, no half file stays: see [`IncomingFile`].
    async fn save_file(
        &self,
        place: usize,
        store: &dyn DownloadStore,
        name: &SafeFileName,
    ) -> Result<String, SaveError> {
        let before = self.saved.bytes.load(Ordering::Relaxed);
        let written = tokio::select! {
            biased;
            () = self.stop.cancelled() => Err(SaveError::Stopped),
            written = self.write(place, store, name) => written,
        };
        // Nothing stops the last step. Otherwise nobody would know whether the file is there.
        let saved = match written {
            Ok(file) => file.commit().await.map_err(cannot_write),
            Err(error) => Err(error),
        };
        if saved.is_err() {
            self.saved.bytes.store(before, Ordering::Relaxed);
        }
        saved
    }

    async fn write(
        &self,
        place: usize,
        store: &dyn DownloadStore,
        name: &SafeFileName,
    ) -> Result<Box<dyn IncomingFile>, SaveError> {
        let why = |error| match error {
            CopiedFileError::Changed => SaveError::Changed,
            CopiedFileError::Unreadable => SaveError::Unreadable(place),
            CopiedFileError::Stopped => SaveError::Stopped,
            CopiedFileError::Silent => SaveError::Silent,
        };
        let mut reader = self.files.open(place, 0).await.map_err(why)?;
        let mut file = store.begin(name).await.map_err(cannot_write)?;
        while let Some(piece) = reader.next().await.map_err(why)? {
            file.write(&piece).await.map_err(cannot_write)?;
            let length = piece.len() as u64;
            self.saved.bytes.fetch_add(length, Ordering::Relaxed);
        }
        Ok(file)
    }
}

/// The reason can have the name of the file in it, so it is not for the log.
fn cannot_write(_: StorageError) -> SaveError {
    tracing::warn!("a copied file cannot be saved");
    SaveError::CannotWrite
}
