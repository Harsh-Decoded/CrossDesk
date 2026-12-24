//! Files on the clipboard.
//!
//! Copied files of another device show up in a folder of their own, as a file system that fetches
//! contents when they are read. The clipboard gets only their paths, as with every other copy, so
//! every program can paste them.

mod clipboard_reader;
mod copies;
#[cfg(test)]
mod fake;
mod file_system;
mod mounts;
#[cfg(test)]
mod other_program;
mod owner;
mod reads;
mod screen_lock;
mod selection;
#[cfg(test)]
mod tests;
mod text;
mod tree;
mod uris;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use cdrp_application::CancellationToken;
use cdrp_application::ports::{
    CopiedFiles, CopiedHere, FileClipboardPort, OfferedFiles, SystemError,
};
use tokio::runtime::Handle;

use self::copies::Copies;
use self::file_system::{CopiedFileSystem, Owner};
use self::mounts::{Mount, MountFolders};
use self::screen_lock::ScreenLock;
use self::selection::{Format, Selection};
use self::text::is_clipboard_of_x11;
pub(crate) use self::text::look_at_text;

/// An error if this computer cannot show files of other devices, or has no clipboard.
pub(crate) fn file_clipboard(runtime: Handle) -> Result<Arc<dyn FileClipboardPort>, SystemError> {
    let clipboard = LinuxFileClipboard::new(MountFolders::of_this_user()?, runtime)?;
    Ok(Arc::new(clipboard))
}

struct LinuxFileClipboard {
    folders: MountFolders,
    owner: Owner,
    copies: Mutex<Copies>,
    screen_lock: ScreenLock,
    runtime: Handle,
}

impl LinuxFileClipboard {
    fn new(folders: MountFolders, runtime: Handle) -> Result<Self, SystemError> {
        folders.release_abandoned();
        // The other devices hear that files can be pasted here, so it must be true.
        folders.try_out()?;
        if !is_clipboard_of_x11() {
            let message = "this Wayland desktop keeps the copied files of its programs to itself";
            return Err(SystemError::Unsupported(message.to_owned()));
        }
        Ok(Self {
            owner: folders.owner()?,
            folders,
            copies: Mutex::new(Copies::new()?),
            screen_lock: ScreenLock::follow(&runtime),
            runtime,
        })
    }
}

impl FileClipboardPort for LinuxFileClipboard {
    fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError> {
        let mut copies = self.copies.lock().unwrap_or_else(PoisonError::into_inner);
        let is_from_here =
            |copied: &CopiedHere| !copied.paths.iter().any(|path| self.folders.hold(path));
        Ok(copies.last()?.filter(is_from_here))
    }

    fn offer(&self, files: Arc<dyn CopiedFiles>) -> Result<Box<dyn OfferedFiles>, SystemError> {
        let stopped = CancellationToken::new();
        let file_system =
            CopiedFileSystem::new(&files, self.owner, stopped.clone(), self.runtime.clone());
        let mount = self.folders.mount(file_system)?;
        let copied = files.list().entries().iter();
        let copied = copied.filter(|entry| entry.folder.is_none());
        let paths: Vec<PathBuf> = copied
            .map(|entry| mount.folder().join(&entry.name))
            .collect();
        let formats = vec![
            Format {
                name: uris::URI_LIST,
                content: uris::uri_list(&paths).into_bytes(),
            },
            Format {
                name: uris::GNOME_COPIED_FILES,
                content: uris::gnome_copied_files(&paths).into_bytes(),
            },
        ];
        Ok(Box::new(Offered {
            selection: Selection::take(formats)?,
            stopped,
            _files: files,
            _mount: mount,
        }))
    }

    fn is_locked(&self) -> bool {
        self.screen_lock.is_locked()
    }
}

struct Offered {
    selection: Selection,
    stopped: CancellationToken,
    /// The file system has no hold on them: without this it opens nothing any more.
    _files: Arc<dyn CopiedFiles>,
    _mount: Mount,
}

impl OfferedFiles for Offered {
    fn is_on_clipboard(&self) -> bool {
        self.selection.is_ours()
    }

    fn withdraw(&self) {
        self.selection.give_up();
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        // Before the fields go: a mount is only free once no program waits for a read any more.
        self.selection.give_up();
        self.stopped.cancel();
    }
}
