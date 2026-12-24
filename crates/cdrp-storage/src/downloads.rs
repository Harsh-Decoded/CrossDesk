//! Received files go to a download folder. Data is written to a hidden `.part` file
//! and only renamed to its real name after the checksum is verified.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use cdrp_application::ports::{DownloadStore, IncomingFile, NewFolder, OutgoingFile, StorageError};
use cdrp_domain::transfer::SafeFileName;
use tempfile::{PathPersistError, TempPath};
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

    async fn new_folder(&self, name: &SafeFileName) -> Result<NewFolder, StorageError> {
        let (parent, name) = (self.folder.clone(), name.clone());
        let folder = tokio::task::spawn_blocking(move || make_folder(&parent, &name))
            .await
            .map_err(io_error)?
            .map_err(io_error)?;
        Ok(NewFolder {
            path: folder.display().to_string(),
            store: Arc::new(Self::new(folder)),
        })
    }
}

fn make_folder(parent: &Path, name: &SafeFileName) -> io::Result<PathBuf> {
    std::fs::create_dir_all(parent)?;
    let numbered = (2..MAX_DUPLICATES).map(|n| name.numbered_folder(n));
    for candidate in std::iter::once(name.as_str().to_owned()).chain(numbered) {
        let folder = parent.join(candidate);
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(taken) if is_taken(&taken) => {}
            Err(cannot) => return Err(cannot),
        }
    }
    Err(too_many())
}

fn too_many() -> io::Error {
    io::Error::other("too many files with the same name")
}

fn create(path: PathBuf) -> io::Result<(std::fs::File, TempPath)> {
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

/// Moves the file to the first free name: `a.txt`, `a (2).txt`, `a (3).txt`, ...
///
/// Looking for a free name and taking it is one step. Otherwise two files that arrive together
/// could get the same name, and one of them would be lost.
fn move_to_free_name(
    mut temporary: TempPath,
    folder: &Path,
    name: &SafeFileName,
) -> io::Result<PathBuf> {
    let numbered = (2..MAX_DUPLICATES).map(|n| name.numbered(n));
    for candidate in std::iter::once(name.as_str().to_owned()).chain(numbered) {
        let target = folder.join(candidate);
        match temporary.persist_noclobber(&target) {
            Ok(()) => return Ok(target),
            Err(taken) if is_taken(&taken.error) => temporary = taken.path,
            Err(cannot) => match move_over_placeholder(cannot.path, &target) {
                Ok(()) => return Ok(target),
                Err(taken) if is_taken(&taken.error) => temporary = taken.path,
                Err(cannot) => return Err(cannot.error),
            },
        }
    }
    Err(too_many())
}

fn is_taken(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::AlreadyExists
}

/// Some network folders can only rename in a way that replaces what is there. In such a folder an
/// empty file takes the name first.
fn move_over_placeholder(temporary: TempPath, target: &Path) -> Result<(), PathPersistError> {
    if let Err(error) = std::fs::File::create_new(target) {
        return Err(PathPersistError {
            error,
            path: temporary,
        });
    }
    temporary.persist(target).inspect_err(|_| {
        // Best effort: nothing arrived, so nothing should be there.
        let _ = std::fs::remove_file(target);
    })
}

#[async_trait]
impl IncomingFile for PartFile {
    async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        self.file.write_all(chunk).await.map_err(io_error)
    }

    async fn commit(mut self: Box<Self>) -> Result<String, StorageError> {
        self.file.flush().await.map_err(io_error)?;
        self.file.sync_all().await.map_err(io_error)?;
        let Self {
            file,
            temporary,
            folder,
            name,
        } = *self;
        // Closed first, so that Windows can remove it if it gets no name.
        drop(file.into_std().await);
        let moving = move || move_to_free_name(temporary, &folder, &name);
        let target = tokio::task::spawn_blocking(moving)
            .await
            .map_err(io_error)?
            .map_err(io_error)?;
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
    async fn folders_get_unique_names_and_take_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderDownloadStore::new(dir.path().join("CrossDesk"));
        let name = SafeFileName::sanitize("Plans 1.2").unwrap();
        for expected in ["Plans 1.2", "Plans 1.2 (2)"] {
            let folder = store.new_folder(&name).await.unwrap();
            let there = dir.path().join("CrossDesk").join(expected);
            assert_eq!(Path::new(&folder.path), there);
            let file = folder.store.begin(&name).await.unwrap();
            let file = file.commit().await.unwrap();
            assert_eq!(Path::new(&file), there.join("Plans 1.2"));
        }
    }

    async fn received(store: &FolderDownloadStore, name: &str) -> Box<dyn IncomingFile> {
        let name = SafeFileName::sanitize(name).unwrap();
        store.begin(&name).await.unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn files_with_one_name_that_arrive_together_are_all_kept() {
        const FILES: usize = 40;
        let dir = tempfile::tempdir().unwrap();
        let store = FolderDownloadStore::new(dir.path().to_path_buf());
        let mut commits = tokio::task::JoinSet::new();
        for _ in 0..FILES {
            commits.spawn(received(&store, "invoice.pdf").await.commit());
        }
        let paths = commits.join_all().await.into_iter().map(Result::unwrap);
        let different: std::collections::HashSet<String> = paths.collect();
        assert_eq!(different.len(), FILES);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), FILES);
    }

    #[test]
    fn a_folder_that_only_replaces_keeps_files_that_are_there() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a.txt");
        let part = |text: &str| {
            let path = dir.path().join(".a.part");
            std::fs::write(&path, text).unwrap();
            TempPath::try_from_path(path).unwrap()
        };

        move_over_placeholder(part("first"), &target).unwrap();
        let refused = move_over_placeholder(part("second"), &target).unwrap_err();

        assert!(is_taken(&refused.error));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "first");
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
