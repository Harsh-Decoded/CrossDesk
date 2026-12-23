//! Received files go to a download folder. Data is written to a hidden `.part` file
//! and only renamed to its real name after the checksum is verified.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use cdrp_application::ports::{DownloadStore, IncomingFile, OutgoingFile, StorageError};
use cdrp_domain::transfer::SafeFileName;
use tempfile::TempPath;
use tokio::fs::{self, File};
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
        // In one piece on its own thread: if nobody waits for it any more, the file that was
        // just created is removed as well.
        let (file, temporary) = tokio::task::spawn_blocking(move || create(temporary))
            .await
            .map_err(io_error)?
            .map_err(io_error)?;
        Ok(Box::new(PartFile {
            file: File::from_std(file),
            temporary,
            folder: self.folder.clone(),
            name: name.clone(),
        }))
    }
}

fn create(path: PathBuf) -> std::io::Result<(std::fs::File, TempPath)> {
    let file = std::fs::File::create_new(&path)?;
    Ok((file, TempPath::try_from_path(path)?))
}

/// A file on its way in. However that ends, dropping this removes what was written so far.
struct PartFile {
    /// Closed before `temporary` removes it, because Windows keeps files that are still open.
    file: File,
    temporary: TempPath,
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
        self.temporary.persist(&target).map_err(io_error)?;
        Ok(target.display().to_string())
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
    async fn a_file_that_is_not_committed_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderDownloadStore::new(dir.path().to_path_buf());
        let name = SafeFileName::sanitize("b.bin").unwrap();
        let mut file = store.begin(&name).await.unwrap();
        file.write(b"partial").await.unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        drop(file);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_committed_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderDownloadStore::new(dir.path().to_path_buf());
        let name = SafeFileName::sanitize("c.txt").unwrap();
        let mut file = store.begin(&name).await.unwrap();
        file.write(b"complete").await.unwrap();
        // Every name is taken.
        std::fs::write(dir.path().join("c.txt"), b"").unwrap();
        for n in 2..MAX_DUPLICATES {
            std::fs::write(dir.path().join(name.numbered(n)), b"").unwrap();
        }
        assert!(file.commit().await.is_err());
        let files = std::fs::read_dir(dir.path()).unwrap().flatten();
        let half = files.filter(|file| file.path().extension().is_some_and(|e| e == "part"));
        assert_eq!(half.count(), 0);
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
