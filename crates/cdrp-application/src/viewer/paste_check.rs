//! Somebody presses Ctrl+V in the picture of the host. If they copied files that cannot be pasted
//! there, they have to know why nothing happens.

use std::collections::HashSet;
use std::sync::Arc;

use cdrp_domain::{InputEvent, PermissionSet, Platform};
use cdrp_protocol::pb;
use tokio::sync::watch;

use crate::clipboard_sync::ClipboardSync;
use crate::ports::{FileClipboardPort, PasteProblem, ViewerEvent, ViewerObserver};

/// Where the keys are on the keyboard, as in [`cdrp_domain::KeyCode`]: Ctrl on the left and on the
/// right.
const CTRL: [u16; 2] = [29, 97];
const V: u16 = 47;
/// The keys that paste, for a button that presses them.
pub const PASTE_KEYS: [u16; 2] = [CTRL[0], V];

#[derive(Debug, Default)]
pub(super) struct PasteKeys {
    held_ctrl: HashSet<u16>,
}

impl PasteKeys {
    /// Follows the keys, and returns whether this one pastes.
    pub(super) fn is_paste(&mut self, event: &InputEvent) -> bool {
        let InputEvent::Key { code, pressed } = event else {
            return false;
        };
        let key = code.evdev();
        if !pressed {
            self.held_ctrl.remove(&key);
        } else if CTRL.contains(&key) {
            self.held_ctrl.insert(key);
        }
        *pressed && key == V && !self.held_ctrl.is_empty()
    }
}

#[derive(Clone)]
pub(super) struct PasteCheck {
    pub clipboard: Arc<dyn FileClipboardPort>,
    pub sync: ClipboardSync,
    pub permissions: watch::Receiver<PermissionSet>,
    pub host: Platform,
    /// What the host can do with copied files. Older ones do not tell.
    pub there: Option<pb::CopiedFilesSupport>,
    pub events: Arc<dyn ViewerObserver>,
}

impl PasteCheck {
    pub(super) async fn run(self) {
        if let Some(problem) = self.problem().await {
            self.events
                .on_viewer_event(ViewerEvent::PasteProblem(problem));
        }
    }

    /// `None` when the files on the clipboard can be pasted, and when there are none.
    async fn problem(&self) -> Option<PasteProblem> {
        let clipboard = Arc::clone(&self.clipboard);
        let copied = tokio::task::spawn_blocking(move || clipboard.copied_here()).await;
        let copied = copied.ok()?.ok()??;
        self.why_no_files()
            .or_else(|| self.sync.giver()?.why_not_given(&copied))
    }

    /// Why no files can be pasted now, whichever they are.
    pub(super) fn why_no_files(&self) -> Option<PasteProblem> {
        let Some(giver) = self.sync.giver() else {
            return Some(why_not_there(self.host, self.there));
        };
        let allowed = *self.permissions.borrow();
        PasteProblem::of_session(allowed, giver.sharing().is_switched_on())
    }
}

/// Why files can never be pasted on this host.
const fn why_not_there(host: Platform, there: Option<pb::CopiedFilesSupport>) -> PasteProblem {
    match (host, there) {
        (phone, _) if phone.is_phone() => PasteProblem::Phone,
        (_, None) => PasteProblem::OldVersion,
        (_, Some(_)) => PasteProblem::NotPossible,
    }
}

#[cfg(test)]
mod tests {
    use cdrp_domain::KeyCode;

    use super::*;

    #[test]
    fn only_v_together_with_ctrl_pastes() {
        let mut keys = PasteKeys::default();
        let mut press = |code, pressed| {
            let code = KeyCode::new(code).unwrap();
            keys.is_paste(&InputEvent::Key { code, pressed })
        };
        const C: u32 = 46;
        let (left, right, v) = (29, 97, u32::from(V));
        assert!(!press(v, true));
        assert!(!press(left, true));
        assert!(!press(C, true));
        assert!(press(v, true));
        assert!(!press(v, false));
        assert!(press(v, true));
        assert!(!press(right, true));
        assert!(!press(left, false));
        assert!(press(v, true));
        assert!(!press(right, false));
        assert!(!press(v, true));
    }

    #[test]
    fn only_a_host_that_does_not_tell_is_an_old_one() {
        let neither = Some(pb::CopiedFilesSupport::default());
        let why = |host, there| why_not_there(host, there);
        assert_eq!(why(Platform::Linux, None), PasteProblem::OldVersion);
        assert_eq!(why(Platform::Linux, neither), PasteProblem::NotPossible);
        assert_eq!(why(Platform::Android, None), PasteProblem::Phone);
        assert_eq!(why(Platform::Android, neither), PasteProblem::Phone);
    }
}
