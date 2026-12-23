//! The files that somebody copied in a program on this computer.

use std::path::PathBuf;
use std::sync::Mutex;

use cdrp_application::ports::{CopiedHere, SystemError};
use windows::Win32::System::DataExchange::{
    GetClipboardSequenceNumber, IsClipboardFormatAvailable,
};
use windows::Win32::System::Ole::CF_HDROP;

use super::exclusive_clipboard::{Busy, ClipboardWindow};
use super::holder::{Holder, is_stuck};

pub(super) struct CopiedHereReader(Mutex<Inner>);

struct Inner {
    clipboard: arboard::Clipboard,
    last: Option<Look>,
}

struct Look {
    /// Windows counts how often the clipboard changes.
    change: u32,
    found: Option<Found>,
}

struct Found {
    files: CopiedHere,
    holder: Holder,
}

impl Look {
    fn files(&self) -> Option<CopiedHere> {
        self.found.as_ref().map(|found| found.files.clone())
    }

    /// The number of the copy that was there already. `None` when somebody copied again, perhaps
    /// the same files.
    fn same_copy(&self, paths: &[PathBuf], holder: &Holder) -> Option<u64> {
        let found = self.found.as_ref()?;
        let is_same = found.files.paths == paths && holder.let_go_since(&found.holder);
        is_same.then_some(found.files.copy)
    }
}

impl CopiedHereReader {
    pub(super) fn new() -> Result<Self, SystemError> {
        let clipboard = arboard::Clipboard::new().map_err(other)?;
        let last = None;
        Ok(Self(Mutex::new(Inner { clipboard, last })))
    }

    /// Opens the clipboard only when something changed on it.
    ///
    /// Files of another device are not found: Windows calls only files that exist here a list of
    /// files (`CF_HDROP`).
    pub(super) fn read(&self) -> Result<Option<CopiedHere>, SystemError> {
        let mut inner = self.0.lock().map_err(other)?;
        let change = count_of_changes();
        if let Some(last) = inner.last.as_ref().filter(|last| last.change == change) {
            return Ok(last.files());
        }
        if is_stuck() {
            return Err(other("the program that copied does not answer"));
        }
        let paths = match inner.clipboard.get().file_list() {
            Ok(paths) => paths,
            Err(arboard::Error::ContentNotAvailable) if !are_files_there() => Vec::new(),
            // Another program has it open, or the one with the files does not give them.
            Err(error) => return Err(other(error)),
        };
        let holder = (!paths.is_empty()).then(holder_now).transpose()?;
        // Perhaps these are not the files that the number belongs to. The next look tells.
        if count_of_changes() != change {
            return Err(other("the clipboard changed while it was read"));
        }
        let found = holder.map(|holder| {
            let last = inner.last.as_ref();
            let same = last.and_then(|last| last.same_copy(&paths, &holder));
            let copy = same.unwrap_or_else(|| change.into());
            let files = CopiedHere { copy, paths };
            Found { files, holder }
        });
        let look = inner.last.insert(Look { change, found });
        Ok(look.files())
    }
}

fn holder_now() -> Result<Holder, SystemError> {
    let window = ClipboardWindow::new().map_err(other)?;
    let clipboard = window.open_clipboard();
    let clipboard = clipboard.map_err(|Busy| other("another program has the clipboard open"))?;
    Ok(Holder::of(&clipboard))
}

fn are_files_there() -> bool {
    #[allow(unsafe_code)]
    // SAFETY: always allowed. Does not open the clipboard.
    unsafe { IsClipboardFormatAvailable(CF_HDROP.0.into()) }.is_ok()
}

fn count_of_changes() -> u32 {
    #[allow(unsafe_code)]
    // SAFETY: always allowed. Does not open the clipboard.
    unsafe {
        GetClipboardSequenceNumber()
    }
}

fn other(error: impl std::fmt::Display) -> SystemError {
    SystemError::Other(error.to_string())
}
