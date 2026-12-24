//! Notices that somebody copied something on this device, and which files.

use std::mem;
use std::path::PathBuf;
use std::time::Duration;

use cdrp_application::ports::{CopiedHere, SystemError};

use super::clipboard_reader::ClipboardReader;
use super::owner::{Change, ClipboardOwner};
use super::uris::{self, GNOME_COPIED_FILES, URI_LIST};

/// How long the program with the copied files may take to name them.
const ANSWER_LIMIT: Duration = Duration::from_secs(2);

/// How often it is asked before nobody waits for it any more. A file manager can be busy, for
/// example with a disk that has to wake up.
const ANSWER_TRIES: u32 = 3;

pub(super) struct Copies {
    /// `None` when the X server was gone at the last look. On Wayland it can come back.
    owner: Option<ClipboardOwner>,
    /// How many copies of files were seen.
    count: u64,
    /// The files that were copied last. They stay here while the clipboard is empty, because a
    /// clipboard manager can bring them back.
    last: Option<CopiedHere>,
    is_on_clipboard: bool,
    /// What happened to the clipboard since its files are known.
    change: Change,
    tries: u32,
}

impl Copies {
    pub fn new() -> Result<Self, SystemError> {
        Ok(Self {
            owner: Some(ClipboardOwner::watch()?),
            count: 0,
            last: None,
            is_on_clipboard: false,
            // Nobody has looked yet.
            change: Change::Copy,
            tries: 0,
        })
    }

    /// The files on the clipboard now. Asks for them only once for every copy. An error if the
    /// program that has them does not answer yet.
    pub fn last(&mut self) -> Result<Option<CopiedHere>, SystemError> {
        let change = self.look_for_change()?;
        if change != Change::Nothing {
            self.change = self.change.max(change);
            self.tries = 0;
        }
        if self.change != Change::Nothing {
            let paths = self.ask_for_paths()?;
            self.remember(paths);
        }
        Ok(self.last.clone().filter(|_| self.is_on_clipboard))
    }

    fn look_for_change(&mut self) -> Result<Change, SystemError> {
        let Some(owner) = &mut self.owner else {
            self.owner = Some(ClipboardOwner::watch()?);
            return Ok(Change::Copy);
        };
        let change = owner.change();
        if change.is_err() {
            self.owner = None;
        }
        change
    }

    fn ask_for_paths(&mut self) -> Result<Vec<PathBuf>, SystemError> {
        self.tries += 1;
        copied_paths().or_else(|error| {
            if self.tries < ANSWER_TRIES {
                return Err(error);
            }
            tracing::debug!(%error, "cannot find out whether files were copied");
            Ok(Vec::new())
        })
    }

    fn remember(&mut self, paths: Vec<PathBuf>) {
        let change = mem::replace(&mut self.change, Change::Nothing);
        self.is_on_clipboard = !paths.is_empty();
        if change == Change::Copy {
            self.last = None;
        }
        let is_known = self.last.as_ref().is_some_and(|last| last.paths == paths);
        if self.is_on_clipboard && !is_known {
            self.count += 1;
            let copy = self.count;
            self.last = Some(CopiedHere { copy, paths });
        }
    }
}

fn copied_paths() -> Result<Vec<PathBuf>, SystemError> {
    let clipboard = ClipboardReader::new(ANSWER_LIMIT)?;
    // The desktop icons of Ubuntu have only the second one.
    for format in [URI_LIST, GNOME_COPIED_FILES] {
        let paths = uris::paths(&clipboard.read(format)?.unwrap_or_default());
        if !paths.is_empty() {
            return Ok(paths);
        }
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::super::other_program::{copy, only_clipboard};
    use super::*;

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn copied_files_are_found_again_after_the_x_server_was_gone() {
        let _alone = only_clipboard();
        let mut copies = Copies::new().unwrap();
        copy(&[(URI_LIST, "file:///home/ana/a.txt")]);
        let before = copies.last().unwrap().unwrap();

        copies.owner.as_ref().unwrap().lose_connection();
        assert!(copies.last().is_err());
        let after = copies.last().unwrap().unwrap();
        assert_eq!(after.paths, before.paths);
        assert_ne!(after.copy, before.copy);
    }
}
