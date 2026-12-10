//! Received files go to a download folder. Data is written to a hidden `.part` file
//! and only renamed to its real name after the checksum is verified.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use cdrp_application::ports::{DownloadStore, IncomingFile, OutgoingFile, StorageError};
use cdrp_domain::transfer::SafeFileName;
use tokio::fs::{self, File, OpenOptions};
use tokio::io::AsyncWriteExt;

use crate::json_file::io_error;

const MAX_DUPLICATES: u32 = 1000;

#[derive(Debug, Clone)]
pub struct FolderDownloadStore {
    folder: PathBuf,
}

impl FolderDownloadStore {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

#[async_trait]
impl DownloadStore for FolderDownloadStore {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        fs::create_dir_all(&self.folder).await.map_err(io_error)?;
        let temporary = self.folder.join(format!(
            ".{}.{}.part",
            name.as_str(),
            uuid::Uuid::new_v4().simple()
        ));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .await
            .map_err(io_error)?;
        Ok(Box::new(PartFile {
            file,
            temporary,
            folder: self.folder.clone(),
            name: name.clone(),
        }))
    }
}

struct PartFile {
    file: File,
    temporary: PathBuf,
    folder: PathBuf,
    name: SafeFileName,
}

impl PartFile {
    /// First free name: `a.txt`, `a (2).txt`, `a (3).txt`, ...
    async fn free_target(&self) -> Result<PathBuf, StorageError> {
        let first = self.folder.join(self.name.as_str());
        if !fs::try_exists(&first).await.map_err(io_error)? {
            return Ok(first);
        }
        for n in 2..MAX_DUPLICATES {
            let candidate = self.folder.join(self.name.numbered(n));
            if !fs::try_exists(&candidate).await.map_err(io_error)? {
                return Ok(candidate);
            }
        }
        Err(StorageError::Io(
            "too many files with the same name".to_owned(),
        ))
    }
}

#[async_trait]
impl IncomingFile for PartFile {
    async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        self.file.write_all(chunk).await.map_err(io_error)
    }

    async fn commit(mut self: Box<Self>) -> Result<String, StorageError> {
        self.file.flush().await.map_err(io_error)?;
        self.file.sync_all().await.map_err(io_error)?;
        let target = self.free_target().await?;
        fs::rename(&self.temporary, &target)
            .await
            .map_err(io_error)?;
        Ok(target.display().to_string())
    }

    async fn discard(self: Box<Self>) {
        drop(self.file);
        let _ = fs::remove_file(&self.temporary).await;
    }
}

/// Opens a local file for sending.
pub async fn open_outgoing_file(path: &Path) -> Result<OutgoingFile, StorageError> {
    let file = File::open(path).await.map_err(io_error)?;
    let metadata = file.metadata().await.map_err(io_error)?;
    if !metadata.is_file() {
        return Err(StorageError::Io("not a regular file".to_owned()));
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| StorageError::Io("path has no file name".to_owned()))?;
    Ok(OutgoingFile {
        name,
        size: metadata.len(),
        reader: Box::new(file),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn committed_files_get_unique_names() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderDownloadStore::new(dir.path().to_path_buf());
        let name = SafeFileName::sanitize("a.txt").unwrap();

        for expected in ["a.txt", "a (2).txt"] {
            let mut file = store.begin(&name).await.unwrap();
            file.write(b"hi").await.unwrap();
            let path = file.commit().await.unwrap();
            assert!(path.ends_with(expected), "{path}");
        }
    }

    #[tokio::test]
    async fn discarded_files_leave_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderDownloadStore::new(dir.path().to_path_buf());
        let mut file = store
            .begin(&SafeFileName::sanitize("b.bin").unwrap())
            .await
            .unwrap();
        file.write(b"partial").await.unwrap();
        file.discard().await;
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn outgoing_file_reports_size_and_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("send.txt");
        std::fs::write(&path, b"12345").unwrap();
        let outgoing = open_outgoing_file(&path).await.unwrap();
        assert_eq!(outgoing.size, 5);
        assert_eq!(outgoing.name, "send.txt");
        assert!(open_outgoing_file(dir.path()).await.is_err());
    }
}
