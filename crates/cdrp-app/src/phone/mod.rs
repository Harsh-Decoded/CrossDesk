//! Copy and paste of files on a phone.
//!
//! A phone has no clipboard for files, and no keys. So every copy has a line on the screen of the
//! session, and its buttons do what Ctrl+C and Ctrl+V do on a computer.

mod board;
mod chosen;
mod clipboard;
mod line;

use std::sync::Arc;
use std::time::Instant;

use cdrp_application::ports::PasteProblem;
use cdrp_application::viewer::{PASTE_KEYS, ViewerSession};

pub use chosen::{ChosenContents, ChosenFile};
pub(crate) use clipboard::PhoneClipboard;

use chosen::ChosenFiles;

use crate::keys::press_keys;

/// What the person on a phone does with files in one session. Cheap to clone.
#[derive(Clone)]
pub struct SessionFiles {
    session: ViewerSession,
    clipboard: Arc<PhoneClipboard>,
}

impl std::fmt::Debug for SessionFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionFiles").finish_non_exhaustive()
    }
}

impl SessionFiles {
    pub(crate) fn new(session: ViewerSession, clipboard: Arc<PhoneClipboard>) -> Self {
        // Nobody can choose files in another window than this one.
        session.set_in_use(true);
        Self { session, clipboard }
    }

    /// Ask this before the person chooses files. If they could not be pasted, a line says why.
    pub fn can_offer(&self) -> bool {
        match self.session.why_no_paste() {
            Some(problem) => self.refuse(problem),
            None => {
                self.clipboard.take_away_problem();
                true
            }
        }
    }

    /// The person chose these files on the phone. They can be pasted from now on.
    pub fn offer(&self, files: Vec<ChosenFile>) {
        if files.is_empty() || !self.can_offer() {
            return;
        }
        match ChosenFiles::new(files) {
            Ok(files) => {
                self.clipboard.choose(files);
                self.session.look_at_clipboard();
            }
            Err(problem) => {
                self.refuse(problem);
            }
        }
    }

    fn refuse(&self, problem: PasteProblem) -> bool {
        self.clipboard.show_problem(problem);
        false
    }

    /// Pastes the chosen files where the person at the phone would paste with a keyboard.
    pub fn paste(&self) {
        if self.clipboard.paste(Instant::now())
            && let Err(error) = press_keys(&self.session, &PASTE_KEYS)
        {
            tracing::warn!(%error, "files cannot be pasted");
        }
    }

    /// Saves what was copied on the other device. `free_bytes`: the room on this phone, if known.
    pub fn save(&self, free_bytes: Option<u64>) {
        self.clipboard.save(free_bytes);
    }

    /// Stops files on their way. The person can start again. `false`: no line of this session.
    pub fn stop(&self, line: &str) -> bool {
        let Some(transfer) = self.clipboard.stop(line) else {
            return false;
        };
        if let Some(transfer) = transfer {
            self.session.stop_transfer(&transfer);
        }
        true
    }

    /// Takes a line away, and the files back if nobody pasted them yet. `false`: as above.
    pub fn close(&self, line: &str) -> bool {
        let is_known = self.clipboard.close(line);
        if is_known {
            self.session.look_at_clipboard();
        }
        is_known
    }

    /// The switch "Share the clipboard".
    pub fn share_clipboard(&self, shared: bool) {
        self.session.set_clipboard_sync(shared);
        self.clipboard.switch(shared);
    }
}
