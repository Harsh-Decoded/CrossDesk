//! Takes the received files along when they get another folder.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cdrp_domain::transfer::SafeFileName;

/// Moves every received file from `old` to `new`, and removes what is left of files that never
/// arrived completely. Nothing in `new` is replaced: a file whose name is taken gets a number.
///
/// Call it before files can arrive. A file that cannot be moved stays, and is tried again the
/// next time.
pub fn move_received_files(old: &Path, new: &Path) {
    remove_half_files(old);
    remove_half_files(new);
    for file in files_in(old) {
        if let Err(error) = move_file(&file, new) {
            tracing::warn!(%error, "a received file could not be moved");
        }
    }
    // Refused by the system as long as something is left in it.
    let _ = fs::remove_dir(old);
}

/// If the app was ended while a file was coming in, its first part is still there, hidden.
fn remove_half_files(folder: &Path) {
    for file in files_in(folder).iter().filter(|file| is_half(file)) {
        if let Err(error) = fs::remove_file(file) {
            tracing::warn!(%error, "a file that did not arrive completely could not be removed");
        }
    }
}

/// As `FolderDownloadStore` names them. The name of a complete file never starts with a dot.
fn is_half(file: &Path) -> bool {
    let is_hidden = name_of(file).is_some_and(|name| name.starts_with('.'));
    is_hidden
        && file
            .extension()
            .is_some_and(|extension| extension == "part")
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect()
}

fn move_file(file: &Path, folder: &Path) -> io::Result<()> {
    let name = name_of(file).ok_or(ErrorKind::InvalidFilename)?;
    fs::create_dir_all(folder)?;
    let target = reserve(folder, name)?;
    fs::rename(file, &target).inspect_err(|_| {
        let _ = fs::remove_file(&target);
    })
}

/// Puts an empty file under the first free name: `a.txt`, `a (2).txt`, `a (3).txt`, ... So
/// whatever gets its place can never replace another file.
fn reserve(folder: &Path, name: &str) -> io::Result<PathBuf> {
    let mut target = folder.join(name);
    let mut number = 1;
    while let Err(error) = File::create_new(&target) {
        if error.kind() != ErrorKind::AlreadyExists {
            return Err(error);
        }
        number += 1;
        let name = SafeFileName::sanitize(name).map_err(io::Error::other)?;
        target = folder.join(name.numbered(number));
    }
    Ok(target)
}

fn name_of(file: &Path) -> Option<&str> {
    file.file_name()?.to_str()
}

#[cfg(test)]
mod tests {
    use cdrp_application::ports::DownloadStore;
    use tempfile::TempDir;

    use super::*;
    use crate::FolderDownloadStore;

    struct Folders {
        root: TempDir,
        old: PathBuf,
        new: PathBuf,
    }

    impl Folders {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let (old, new) = (root.path().join("old"), root.path().join("new"));
            fs::create_dir(&old).unwrap();
            fs::create_dir(&new).unwrap();
            Self { root, old, new }
        }

        fn move_files(&self) {
            move_received_files(&self.old, &self.new);
        }
    }

    /// Every file in a folder with its text, by name.
    fn texts(folder: &Path) -> Vec<(String, String)> {
        let text = |file: &PathBuf| {
            let name = name_of(file).unwrap().to_owned();
            (name, fs::read_to_string(file).unwrap())
        };
        let mut texts: Vec<_> = files_in(folder).iter().map(text).collect();
        texts.sort();
        texts
    }

    fn is(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        let owned = |(name, text): &(&str, &str)| ((*name).to_owned(), (*text).to_owned());
        expected.iter().map(owned).collect()
    }

    #[test]
    fn received_files_move_once() {
        let folders = Folders::new();
        fs::write(folders.old.join("plan.pdf"), "plan").unwrap();
        fs::write(folders.old.join("plan (2).pdf"), "newer plan").unwrap();
        folders.move_files();
        let moved = is(&[("plan (2).pdf", "newer plan"), ("plan.pdf", "plan")]);
        assert_eq!(texts(&folders.new), moved);
        assert!(!folders.old.exists());

        folders.move_files();
        assert_eq!(texts(&folders.new), moved);
        assert_eq!(fs::read_dir(folders.root.path()).unwrap().count(), 1);
    }

    #[test]
    fn no_file_replaces_another_one() {
        let folders = Folders::new();
        fs::write(folders.old.join("plan.pdf"), "from before").unwrap();
        fs::write(folders.new.join("plan.pdf"), "first").unwrap();
        fs::write(folders.new.join("plan (2).pdf"), "second").unwrap();
        folders.move_files();
        assert_eq!(
            texts(&folders.new),
            is(&[
                ("plan (2).pdf", "second"),
                ("plan (3).pdf", "from before"),
                ("plan.pdf", "first"),
            ])
        );
    }

    #[test]
    fn a_file_that_cannot_move_is_kept() {
        let folders = Folders::new();
        fs::write(folders.old.join("plan.pdf"), "plan").unwrap();
        let in_the_way = folders.root.path().join("a file");
        fs::write(&in_the_way, "").unwrap();
        move_received_files(&folders.old, &in_the_way);
        assert_eq!(texts(&folders.old), is(&[("plan.pdf", "plan")]));
    }

    #[tokio::test]
    async fn what_never_arrived_completely_is_removed() {
        let folders = Folders::new();
        let name = SafeFileName::sanitize("film.mp4").unwrap();
        for folder in [&folders.old, &folders.new] {
            let store = FolderDownloadStore::new(folder.clone());
            let mut file = store.begin(&name).await.unwrap();
            file.write(b"half").await.unwrap();
            // The system ended the app, so nothing could tidy up.
            std::mem::forget(file);
            assert_eq!(files_in(folder).len(), 1);
        }
        fs::write(folders.new.join(".hidden"), "of somebody else").unwrap();
        folders.move_files();
        assert_eq!(texts(&folders.new), is(&[(".hidden", "of somebody else")]));
        assert!(!folders.old.exists());
    }
}
