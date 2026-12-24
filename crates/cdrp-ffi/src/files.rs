//! Files on the phone that only Kotlin or Swift can read or write, because its system does not
//! let the core do that. Every call comes from a thread that may wait.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use cdrp_application::ports::{DownloadStore, IncomingFile, NewFolder, StorageError};
use cdrp_domain::transfer::SafeFileName;
use tokio::runtime::Handle;
use tokio::task::spawn_blocking;

use crate::error::PhoneError;

// ---------------------------------------------------------------- chosen on the phone

/// A file that the person chose, to paste it on the other device.
#[derive(uniffi::Record)]
pub struct ChosenFile {
    pub name: String,
    pub size: u64,
    /// Seconds since 1970, if the phone knows it.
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

#[uniffi::export(with_foreign)]
pub trait ChosenContents: Send + Sync {
    /// Up to `length` bytes from `start` on, fewer only at the end of the file. `None` if the file
    /// cannot be read. Two calls can come at the same time.
    fn read(&self, start: u64, length: u32) -> Option<Vec<u8>>;
    /// Nobody needs the file any more. The last call.
    fn let_go(&self);
}

struct ForeignContents(OffThread<OpenContents>);

/// Let go when it is dropped.
struct OpenContents(Arc<dyn ChosenContents>);

impl Drop for OpenContents {
    fn drop(&mut self) {
        self.0.let_go();
    }
}

impl cdrp_app::ChosenContents for ForeignContents {
    fn read(&self, start: u64, length: u32) -> Option<Vec<u8>> {
        self.0.value.as_ref()?.0.read(start, length)
    }
}

/// Dropping this lets go of the value on a thread that may wait. While the core ends there is no
/// such thread any more, so then it happens at once.
struct OffThread<T: Send + 'static> {
    /// Until this is dropped.
    value: Option<T>,
    runtime: Handle,
}

impl<T: Send + 'static> Drop for OffThread<T> {
    fn drop(&mut self) {
        let value = self.value.take();
        self.runtime.spawn_blocking(move || drop(value));
    }
}

impl ChosenFile {
    pub(crate) fn into_core(self, runtime: &Handle) -> cdrp_app::ChosenFile {
        cdrp_app::ChosenFile {
            name: self.name,
            size: self.size,
            modified: self.modified,
            contents: Arc::new(ForeignContents(OffThread {
                value: Some(OpenContents(self.contents)),
                runtime: runtime.clone(),
            })),
        }
    }
}

// ---------------------------------------------------------------- received on the phone

/// Where the person finds the files that this phone receives.
#[derive(uniffi::Enum)]
pub enum DownloadPlace {
    /// In a folder that the app may write to (iOS).
    Folder { path: String },
    /// Where the system of the phone looks after them (Android).
    Phone { downloads: Arc<dyn PhoneDownloads> },
}

impl std::fmt::Debug for DownloadPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Folder { .. } => "Folder",
            Self::Phone { .. } => "Phone",
        })
    }
}

/// The place for received files, where the system of the phone looks after it (Android).
#[uniffi::export(with_foreign)]
pub trait PhoneDownloads: Send + Sync {
    /// Starts a file that the person does not see before it is complete. If the name is taken, it
    /// gets a number: "plan (2).pdf".
    fn begin(&self, name: String) -> Result<Arc<dyn PhoneDownload>, PhoneError>;
    /// Makes a folder in this one. Its name gets a number in the same way.
    fn new_folder(&self, name: String) -> Result<PhoneFolder, PhoneError>;
}

#[derive(uniffi::Record)]
pub struct PhoneFolder {
    /// Saves files into the folder.
    pub downloads: Arc<dyn PhoneDownloads>,
    /// "Download/CrossDesk/Plans"
    pub place: String,
}

impl std::fmt::Debug for PhoneFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhoneFolder").finish_non_exhaustive()
    }
}

/// One file that is being received.
#[uniffi::export(with_foreign)]
pub trait PhoneDownload: Send + Sync {
    fn write(&self, piece: Vec<u8>) -> Result<(), PhoneError>;
    /// The file is complete. Returns its place, "Download/CrossDesk/plan.pdf".
    fn finish(&self) -> Result<String, PhoneError>;
    /// The rest will not come: removes the file. Also after `write` or `finish` has failed.
    fn discard(&self);
}

pub(crate) struct ForeignDownloads(pub Arc<dyn PhoneDownloads>);

#[async_trait]
impl DownloadStore for ForeignDownloads {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        let (downloads, name) = (Arc::clone(&self.0), name.as_str().to_owned());
        // In one piece: if nobody waits for it any more, the new file is removed as well.
        let file = waiting(move || {
            let file = Arc::new(HalfFile {
                file: downloads.begin(name)?,
                is_complete: AtomicBool::new(false),
            });
            Ok(ForeignFile(OffThread {
                value: Some(file),
                runtime: Handle::current(),
            }))
        });
        Ok(Box::new(file.await?))
    }

    async fn new_folder(&self, name: &SafeFileName) -> Result<NewFolder, StorageError> {
        let (downloads, name) = (Arc::clone(&self.0), name.as_str().to_owned());
        let folder = waiting(move || downloads.new_folder(name)).await?;
        Ok(NewFolder {
            store: Arc::new(Self(folder.downloads)),
            path: folder.place,
        })
    }
}

/// A call that is running has a share of the file, so it is not discarded before that call ends.
struct ForeignFile(OffThread<Arc<HalfFile>>);

/// Discarded when it is dropped, unless it is complete.
struct HalfFile {
    file: Arc<dyn PhoneDownload>,
    is_complete: AtomicBool,
}

impl HalfFile {
    fn finish(&self) -> Result<String, PhoneError> {
        let place = self.file.finish()?;
        self.is_complete.store(true, Ordering::Relaxed);
        Ok(place)
    }
}

impl Drop for HalfFile {
    fn drop(&mut self) {
        if !*self.is_complete.get_mut() {
            self.file.discard();
        }
    }
}

impl ForeignFile {
    fn file(&self) -> Result<Arc<HalfFile>, StorageError> {
        let file = self.0.value.clone();
        file.ok_or_else(|| StorageError::Io("the file is gone".to_owned()))
    }
}

#[async_trait]
impl IncomingFile for ForeignFile {
    async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        let (file, piece) = (self.file()?, chunk.to_vec());
        waiting(move || file.file.write(piece)).await
    }

    async fn commit(self: Box<Self>) -> Result<String, StorageError> {
        let file = self.file()?;
        waiting(move || file.finish()).await
    }
}

/// Calls the app where nothing else has to wait for it.
async fn waiting<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, PhoneError> + Send + 'static,
) -> Result<T, StorageError> {
    let result = spawn_blocking(call).await;
    let result = result.map_err(|error| StorageError::Io(error.to_string()))?;
    result.map_err(|error| StorageError::Io(error.to_string()))
}
