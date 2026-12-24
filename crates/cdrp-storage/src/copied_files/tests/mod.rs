//! Copied files on a real disk.

mod listing;
mod reading;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cdrp_application::ports::{CopiedFiles, CopiedHere, ListError, LocalFilesPort};
use tempfile::TempDir;

use super::LocalFiles;

/// A folder of its own for each test.
struct Disk(TempDir);

impl Disk {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    /// With the separators of this system: `mklink` takes a `/` for an option.
    fn at(&self, name: &str) -> PathBuf {
        let mut path = self.0.path().to_path_buf();
        path.extend(name.split('/'));
        path
    }

    fn file(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.at(name);
        fs::write(&path, content).unwrap();
        path
    }

    fn folder(&self, name: &str) -> PathBuf {
        let path = self.at(name);
        fs::create_dir(&path).unwrap();
        path
    }
}

fn list<P: AsRef<Path>>(paths: &[P]) -> Result<Arc<dyn CopiedFiles>, ListError> {
    let paths = paths.iter().map(|path| path.as_ref().into()).collect();
    LocalFiles.list(&CopiedHere { copy: 1, paths })
}

/// Every entry in the order of the list, with the folders it is in: `Plans/ground.pdf`.
fn names(files: &Arc<dyn CopiedFiles>) -> Vec<String> {
    let places = 0..files.list().entries().len();
    let name = |place| files.list().path_of(place).join("/");
    places.map(name).collect()
}

/// Says whether this system lets us make one.
#[cfg(unix)]
fn link_to_file(to: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(to, link).unwrap();
    true
}

#[cfg(unix)]
fn link_to_folder(to: &Path, link: &Path) {
    std::os::unix::fs::symlink(to, link).unwrap();
}

#[cfg(unix)]
fn make_pipe(path: &Path) {
    let made = std::process::Command::new("mkfifo").arg(path).status();
    assert!(made.unwrap().success());
}

/// Says whether this system lets us make one: Windows allows it only to administrators and in its
/// developer mode.
#[cfg(windows)]
fn link_to_file(to: &Path, link: &Path) -> bool {
    let made = std::os::windows::fs::symlink_file(to, link).is_ok();
    // Wine only says that it made one.
    made && fs::symlink_metadata(link).is_ok()
}

/// A junction: everybody may make one, and it is what most links on Windows are.
#[cfg(windows)]
fn link_to_folder(to: &Path, link: &Path) {
    let mut mklink = std::process::Command::new("cmd");
    let made = mklink.args(["/C", "mklink", "/J"]).arg(link).arg(to);
    let output = made.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(fs::symlink_metadata(link).is_ok(), "Wine cannot do it");
}
