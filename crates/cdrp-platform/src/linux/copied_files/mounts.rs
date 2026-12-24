//! The folders in which files of other devices show up.

use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use cdrp_application::ports::SystemError;
use fuser::{BackgroundSession, Config, Filesystem, MountOption, Session};

use super::file_system::{NoFiles, Owner};
use crate::linux::x11::system_error;

const RUNTIME_DIR: &str = "XDG_RUNTIME_DIR";
const OWNER_ONLY: u32 = 0o700;

/// How long anybody waits for an unmount. It takes some milliseconds, unless a program still has a
/// file open. Then it goes on in the background.
const UNMOUNT_LIMIT: Duration = Duration::from_millis(250);

/// The place of all mounts. Each one has a folder of its own there: `<process>-<number>`.
///
/// File managers show no drives for mounts in the runtime folder of the user, and nobody else can
/// look into it.
pub(super) struct MountFolders(PathBuf);

impl MountFolders {
    pub fn of_this_user() -> Result<Self, SystemError> {
        let runtime_dir = std::env::var_os(RUNTIME_DIR)
            .ok_or_else(|| SystemError::Unsupported(format!("{RUNTIME_DIR} is not set")))?;
        // File managers tell paths without links in them, and `hold` compares.
        let runtime_dir = fs::canonicalize(runtime_dir)
            .map_err(|error| SystemError::Unsupported(format!("{RUNTIME_DIR}: {error}")))?;
        Ok(Self::in_folder(&runtime_dir))
    }

    pub fn in_folder(runtime_dir: &Path) -> Self {
        Self(runtime_dir.join("crossdesk"))
    }

    pub fn hold(&self, path: &Path) -> bool {
        path.starts_with(&self.0)
    }

    pub fn mount(&self, file_system: impl Filesystem) -> Result<Mount, SystemError> {
        let mount = self
            .create_new()
            .and_then(|folder| Mount::new(folder, file_system));
        mount.map_err(|error| {
            let error = error.to_string();
            SystemError::Unsupported(format!("cannot show files with FUSE: {}", error.trim()))
        })
    }

    /// Finds out whether this computer can do it at all.
    pub fn try_out(&self) -> Result<(), SystemError> {
        self.mount(NoFiles).map(drop)
    }

    pub fn owner(&self) -> Result<Owner, SystemError> {
        let folder = fs::metadata(&self.0).map_err(system_error)?;
        Ok(Owner {
            user: folder.uid(),
            group: folder.gid(),
        })
    }

    fn create_new(&self) -> io::Result<PathBuf> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut builder = DirBuilder::new();
        builder.mode(OWNER_ONLY);
        builder.recursive(true).create(&self.0)?;
        builder.recursive(false);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let folder = self.0.join(format!("{}-{number}", process::id()));
            match builder.create(&folder) {
                // From a killed process that had the same number as this one.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                result => return result.map(|()| folder),
            }
        }
    }

    /// Takes away what a killed CrossDesk has left. It cannot be used or read any more.
    pub fn release_abandoned(&self) {
        let Ok(entries) = fs::read_dir(&self.0) else {
            return;
        };
        let folders: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        // Another CrossDesk that runs but does not answer would hold up the look at its folder.
        wait_a_moment_for("crossdesk-tidy", move || {
            for folder in folders {
                if process_of(&folder).is_some_and(|process| is_abandoned(&folder, process)) {
                    release(&folder);
                }
            }
        });
    }
}

/// Does it in a thread of its own, and goes on without it if it takes too long.
fn wait_a_moment_for(name: &str, work: impl FnOnce() + Send + 'static) {
    let (done, wait) = mpsc::channel::<()>();
    let work = move || {
        work();
        drop(done);
    };
    match thread::Builder::new().name(name.to_owned()).spawn(work) {
        // The end of the channel is the sign, so there is never a message.
        Ok(_) => drop(wait.recv_timeout(UNMOUNT_LIMIT)),
        Err(error) => tracing::warn!(%error, "cannot unmount in the background"),
    }
}

fn process_of(folder: &Path) -> Option<u32> {
    let (process, number) = folder.file_name()?.to_str()?.split_once('-')?;
    number.parse::<u64>().ok()?;
    process.parse().ok()
}

fn is_abandoned(folder: &Path, process: u32) -> bool {
    let process_runs = Path::new("/proc").join(process.to_string()).exists();
    // Another program can have got the number of the killed one. The kernel knows it for sure, but
    // tells it only to somebody who looks into the folder: it remembers how the folder itself is.
    let is_broken = || {
        let entries = fs::read_dir(folder);
        entries.is_err_and(|error| error.kind() == ErrorKind::NotConnected)
    };
    !process_runs || is_broken()
}

/// Unmounts and removes the folder. "Lazy", because otherwise a program that has a file open there
/// would keep the mount.
fn release(folder: &Path) {
    let unmount = Command::new("fusermount3")
        .args(["-u", "-z", "-q", "--"])
        .arg(folder)
        .output();
    if let Err(error) = unmount {
        tracing::warn!(%error, "cannot run fusermount3");
    }
    remove(folder);
}

fn remove(folder: &Path) {
    if let Err(error) = fs::remove_dir(folder) {
        tracing::warn!(%error, "a folder for pasted files stays behind");
    }
}

/// A file system that programs of this user can read until this is dropped.
pub(super) struct Mount {
    folder: PathBuf,
    session: Option<BackgroundSession>,
}

impl Mount {
    fn new(folder: PathBuf, file_system: impl Filesystem) -> io::Result<Self> {
        let mut config = Config::default();
        config.mount_options = vec![
            MountOption::RO,
            MountOption::NoSuid,
            MountOption::NoDev,
            MountOption::NoExec,
            MountOption::NoAtime,
            MountOption::FSName("crossdesk".to_owned()),
            MountOption::Subtype("crossdesk".to_owned()),
        ];
        let session = Session::new(file_system, &folder, &config).and_then(Session::spawn);
        if session.is_err() {
            let _ = fs::remove_dir(&folder);
        }
        Ok(Self {
            folder,
            session: Some(session?),
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Drop for Mount {
    fn drop(&mut self) {
        let (folder, session) = (self.folder.clone(), self.session.take());
        // A program that ends right after this must not leave the mount behind, so it waits.
        wait_a_moment_for("crossdesk-unmount", move || {
            if let Some(Err(error)) = session.map(BackgroundSession::umount_and_join) {
                tracing::debug!(%error, "pasted files are still in use");
            }
            remove(&folder);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mount_gets_a_new_folder_that_only_the_owner_can_enter() {
        use std::os::unix::fs::PermissionsExt;

        let runtime_dir = tempfile::tempdir().unwrap();
        let folders = MountFolders::in_folder(runtime_dir.path());
        let (one, two) = (folders.create_new().unwrap(), folders.create_new().unwrap());
        assert_ne!(one, two);
        for folder in [&one, &two, &folders.0] {
            let rights = fs::metadata(folder).unwrap().permissions().mode();
            assert_eq!(rights & 0o777, OWNER_ONLY);
        }
    }

    #[test]
    fn a_path_in_a_mount_is_known_again() {
        let folders = MountFolders::in_folder(Path::new("/run/user/1000"));
        assert!(folders.hold(Path::new("/run/user/1000/crossdesk/12-3/Plans/a.pdf")));
        assert!(!folders.hold(Path::new("/run/user/1000/crossdesk-notes/a.pdf")));
        assert!(!folders.hold(Path::new("/home/ana/crossdesk/a.pdf")));
    }

    #[test]
    fn only_folders_of_ended_processes_are_removed() {
        let runtime_dir = tempfile::tempdir().unwrap();
        let folders = MountFolders::in_folder(runtime_dir.path());
        let own = folders.create_new().unwrap();
        let mut ended = Command::new("true").spawn().unwrap();
        ended.wait().unwrap();
        let abandoned = folders.0.join(format!("{}-1", ended.id()));
        let foreign = folders.0.join("notes");
        fs::create_dir(&abandoned).unwrap();
        fs::create_dir(&foreign).unwrap();

        folders.release_abandoned();

        assert!(!abandoned.exists());
        assert!(own.exists() && foreign.exists());
    }
}
