//! The folder for received files. It can change while the app runs.

use std::path::PathBuf;
use std::sync::RwLock;

use async_trait::async_trait;
use cdrp_application::ports::{DownloadStore, IncomingFile, NewFolder, StorageError};
use cdrp_domain::transfer::SafeFileName;
use cdrp_storage::FolderDownloadStore;

#[derive(Debug)]
pub(crate) struct Downloads {
    folder: RwLock<PathBuf>,
}

impl Downloads {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder: RwLock::new(folder),
        }
    }

    pub fn set(&self, folder: PathBuf) {
        if let Ok(mut current) = self.folder.write() {
            *current = folder;
        }
    }

    pub fn folder(&self) -> PathBuf {
        match self.folder.read() {
            Ok(folder) => folder.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

#[async_trait]
impl DownloadStore for Downloads {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        FolderDownloadStore::new(self.folder()).begin(name).await
    }

    async fn new_folder(&self, name: &SafeFileName) -> Result<NewFolder, StorageError> {
        FolderDownloadStore::new(self.folder())
            .new_folder(name)
            .await
    }
}
