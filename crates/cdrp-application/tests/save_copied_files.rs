//! A phone saves files that were copied on the computer.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::CancellationToken;
use cdrp_application::copied_files::{SaveError, Saved, save};
use cdrp_application::ports::*;
use cdrp_domain::transfer::SafeFileName;
use cdrp_storage::FolderDownloadStore;
use tempfile::TempDir;

mod support;
use support::clipboard::{FakeFile, MemoryClipboard, MemoryFiles, file, folder};

struct Phone {
    downloads: TempDir,
    store: Arc<dyn DownloadStore>,
    saved: Saved,
}

impl Phone {
    fn new() -> Self {
        let downloads = tempfile::tempdir().unwrap();
        let store = Arc::new(FolderDownloadStore::new(downloads.path().to_path_buf()));
        Self {
            downloads,
            store,
            saved: Saved::default(),
        }
    }

    async fn save(&mut self, files: &MemoryFiles) -> Result<(), SaveError> {
        let never = CancellationToken::new();
        save(files, &self.store, &mut self.saved, &never).await
    }

    fn bytes(&self) -> u64 {
        self.saved.bytes().load(Ordering::Relaxed)
    }

    /// Everything in the folder for received files, folders with a slash at the end.
    fn has(&self) -> Vec<String> {
        let mut names = Vec::new();
        collect(self.downloads.path(), "", &mut names);
        names.sort();
        names
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.downloads.path().join(name)).unwrap()
    }
}

fn collect(folder: &Path, before: &str, names: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let name = format!("{before}{}", entry.file_name().to_str().unwrap());
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{name}/"), names);
            names.push(format!("{name}/"));
        } else {
            names.push(name);
        }
    }
}

fn copy(files: &[FakeFile]) -> Arc<MemoryFiles> {
    MemoryClipboard::default().copy_files(files)
}

#[tokio::test]
async fn files_and_folders_are_saved_as_they_were() {
    let mut phone = Phone::new();
    let copied = copy(&[
        file("contract.pdf", 2_500),
        folder("Plans"),
        folder("Old").within(1),
        file("ground.pdf", 1_000).within(2),
        file("empty.txt", 0).within(1),
    ]);
    assert_eq!(phone.saved.bytes_left(copied.list()), 3_500);
    assert_eq!(phone.save(&copied).await, Ok(()));
    let expected = [
        "Plans/",
        "Plans/Old/",
        "Plans/Old/ground.pdf",
        "Plans/empty.txt",
        "contract.pdf",
    ];
    assert_eq!(phone.has(), expected);
    assert_eq!(phone.read("contract.pdf"), copied.contents(0));
    assert_eq!(phone.read("Plans/Old/ground.pdf"), copied.contents(3));
    let place = |name| phone.downloads.path().join(name).display().to_string();
    let paths = ["contract.pdf", "Plans"].map(place);
    assert_eq!(phone.saved.paths(), paths);
    assert_eq!(phone.saved.bytes_left(copied.list()), 0);
    assert!(phone.saved.has_all_of(copied.list()));
    assert_eq!(phone.bytes(), 3_500);
}

#[tokio::test]
async fn names_that_a_phone_cannot_have_are_changed() {
    let mut phone = Phone::new();
    let copied = copy(&[file("con.txt", 1), file(".hidden", 1), file("a?.txt", 1)]);
    assert_eq!(phone.save(&copied).await, Ok(()));
    assert_eq!(phone.has(), ["_con.txt", "a.txt", "hidden"]);
}

#[tokio::test]
async fn one_bad_file_does_not_keep_the_others_away() {
    let mut phone = Phone::new();
    let copied = copy(&[
        file("a.txt", 10),
        file("locked.txt", 2_000).unreadable_from(1_000),
        file("b.txt", 10),
    ]);
    assert_eq!(phone.save(&copied).await, Err(SaveError::Unreadable(1)));
    assert_eq!(phone.has(), ["a.txt", "b.txt"]);
    assert_eq!(phone.saved.paths().len(), 2);
}

#[tokio::test]
async fn another_try_saves_only_the_rest() {
    let mut phone = Phone::new();
    let files = [
        folder("Plans"),
        file("a.txt", 10).within(0),
        file("b.txt", 2_000).within(0),
    ];
    let mut with_trouble = files.clone();
    with_trouble[2] = with_trouble[2].clone().unreadable_from(1_000);
    let first = copy(&with_trouble);
    assert_eq!(phone.save(&first).await, Err(SaveError::Unreadable(2)));
    assert_eq!(phone.has(), ["Plans/", "Plans/a.txt"]);
    assert_eq!(phone.bytes(), 10, "without the half file");

    let second = copy(&files);
    phone.saved.go_on_with(first.list(), second.list());
    assert_eq!(phone.save(&second).await, Ok(()));
    assert_eq!(phone.has(), ["Plans/", "Plans/a.txt", "Plans/b.txt"]);
    assert_eq!(second.opened(), 1);
}

#[tokio::test]
async fn a_file_that_has_changed_is_saved_again() {
    let mut phone = Phone::new();
    let first = copy(&[file("a.txt", 10), file("b.txt", 10)]);
    assert_eq!(phone.save(&first).await, Ok(()));
    let second = copy(&[file("a.txt", 10), file("b.txt", 20)]);
    phone.saved.go_on_with(first.list(), second.list());
    assert_eq!(phone.saved.bytes_left(second.list()), 20);
    assert!(!phone.saved.has_all_of(second.list()));
    assert_eq!(phone.bytes(), 10);
    assert_eq!(phone.save(&second).await, Ok(()));
    assert_eq!(phone.has(), ["a.txt", "b (2).txt", "b.txt"]);
}

/// The person taps "Cancel" just when a file gets its name, or a folder is made.
struct StoppedAtTheEnd {
    folder: Arc<dyn DownloadStore>,
    stop: CancellationToken,
}

#[async_trait]
impl DownloadStore for StoppedAtTheEnd {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        Ok(Box::new(StoppedFile {
            file: self.folder.begin(name).await?,
            stop: self.stop.clone(),
        }))
    }
    async fn new_folder(&self, name: &SafeFileName) -> Result<NewFolder, StorageError> {
        self.stop.cancel();
        tokio::task::yield_now().await;
        self.folder.new_folder(name).await
    }
}

struct StoppedFile {
    file: Box<dyn IncomingFile>,
    stop: CancellationToken,
}

#[async_trait]
impl IncomingFile for StoppedFile {
    async fn write(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        self.file.write(chunk).await
    }
    async fn commit(self: Box<Self>) -> Result<String, StorageError> {
        self.stop.cancel();
        tokio::task::yield_now().await;
        self.file.commit().await
    }
}

#[tokio::test]
async fn nothing_is_saved_twice_after_cancel() {
    for first in [folder("Plans"), file("a.txt", 10)] {
        let mut phone = Phone::new();
        let copied = copy(&[first, file("b.txt", 10)]);
        let stop = CancellationToken::new();
        let store: Arc<dyn DownloadStore> = Arc::new(StoppedAtTheEnd {
            folder: phone.store.clone(),
            stop: stop.clone(),
        });
        let result = save(copied.as_ref(), &store, &mut phone.saved, &stop).await;
        assert_eq!(result, Err(SaveError::Stopped));
        assert_eq!(phone.has().len(), 1);
        assert_eq!(phone.save(&copied).await, Ok(()));
        assert_eq!(phone.has().len(), 2, "{:?}", phone.has());
    }
}

#[tokio::test]
async fn cancel_removes_the_half_file_at_once() {
    let mut phone = Phone::new();
    let copied = copy(&[file("a.txt", 10), file("b.txt", 2_000).silent_from(1_000)]);
    let stop = CancellationToken::new();
    let saving = save(copied.as_ref(), &phone.store, &mut phone.saved, &stop);
    let (result, ()) = tokio::join!(saving, async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.cancel();
    });
    assert_eq!(result, Err(SaveError::Stopped));
    assert_eq!(phone.has(), ["a.txt"]);
    assert_eq!(phone.bytes(), 10);
}

/// A phone without room.
struct Full;

#[async_trait]
impl DownloadStore for Full {
    async fn begin(&self, _: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        Err(StorageError::Io("full".to_owned()))
    }
    async fn new_folder(&self, _: &SafeFileName) -> Result<NewFolder, StorageError> {
        Err(StorageError::Io("full".to_owned()))
    }
}

#[tokio::test]
async fn it_ends_when_nothing_can_be_written() {
    let full: Arc<dyn DownloadStore> = Arc::new(Full);
    for files in [
        [file("a.txt", 10), file("b.txt", 10)],
        [folder("Plans"), file("b.txt", 10).within(0)],
    ] {
        let copied = copy(&files);
        let mut saved = Saved::default();
        let result = save(
            copied.as_ref(),
            &full,
            &mut saved,
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(result, Err(SaveError::CannotWrite));
        assert!(saved.paths().is_empty());
        assert!(copied.opened() < 2);
    }
}
