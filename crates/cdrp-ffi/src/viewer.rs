//! This phone at another device. It shows one connection at a time.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use cdrp_app::{ConnectFailure, Connected, SessionFiles};
use cdrp_application::CancellationToken;
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::InputEvent;
use cdrp_presentation::{Note, Quality, RemoteScreen};
use tokio::runtime::Handle;

use crate::ensure_platform_thread;
use crate::error::FfiError;
use crate::files::ChosenFile;
use crate::types::FfiInputEvent;

/// How connecting went.
#[derive(Debug, uniffi::Enum)]
pub enum Connection {
    Started {
        session: Arc<RemoteSession>,
    },
    /// Show this instead.
    Refused {
        note: Note,
    },
    /// It was stopped, or replaced by a newer connection. There is nothing to show.
    Cancelled,
}

/// A session with another device, controlled from Kotlin or Swift.
#[derive(Debug, uniffi::Object)]
pub struct RemoteSession {
    connected: Connected,
    runtime: Handle,
    sound: Mutex<SoundChoice>,
}

/// The other device is heard only while both are true. The host sends nothing otherwise.
#[derive(Debug, Clone, Copy)]
struct SoundChoice {
    is_on: bool,
    is_app_visible: bool,
}

impl RemoteSession {
    pub(crate) fn new(connected: Connected, runtime: Handle) -> Self {
        Self {
            connected,
            runtime,
            sound: Mutex::new(SoundChoice {
                is_on: true,
                is_app_visible: false,
            }),
        }
    }

    fn change_sound(&self, change: impl FnOnce(&mut SoundChoice)) {
        let mut sound = self.sound.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut sound);
        // Still locked, so that the last change is also the last one that the session hears of.
        let on = sound.is_on && sound.is_app_visible;
        self.connected.session.set_sound(on);
    }

    pub(crate) fn connection(&self) -> &ViewerSession {
        &self.connected.session
    }

    /// `None` without a clipboard.
    fn files(&self) -> Option<&SessionFiles> {
        self.connected.files.as_ref()
    }

    /// `false`: this is not one of the lines about copied files.
    pub(crate) fn close_file(&self, file_id: &str) -> bool {
        self.files().is_some_and(|files| files.close(file_id))
    }
}

#[uniffi::export]
impl RemoteSession {
    /// The `session_id` of the lines about its files.
    pub fn id(&self) -> String {
        self.connected.session.session_id().to_string()
    }

    /// The other device, with what may be done there now.
    pub fn remote(&self) -> RemoteScreen {
        RemoteScreen {
            rights: self.connected.session.permissions().into(),
            ..self.connected.remote.clone()
        }
    }

    /// "418 902": the other device shows the same code.
    pub fn code(&self) -> String {
        self.connected.session.short_auth_code().to_owned()
    }

    pub fn is_active(&self) -> bool {
        self.connected.session.is_active()
    }

    /// Ends the session, and its screen hears `SessionNews.Ended` with what to show then. To leave
    /// that screen without a word, there is `CrossDeskCore.disconnect`.
    pub fn end(&self) {
        self.connected.session.disconnect();
    }

    /// Returns `false` when the event was dropped (not allowed or session closed).
    pub fn send_input(&self, event: FfiInputEvent) -> Result<bool, FfiError> {
        let event = InputEvent::try_from(event)?;
        Ok(self.connected.session.send_input(event))
    }

    /// Presses the keys of a `KeyAction`, all together.
    pub fn press_keys(&self, codes: Vec<u16>) -> Result<(), FfiError> {
        Ok(cdrp_app::press_keys(&self.connected.session, &codes)?)
    }

    pub fn select_screen(&self, id: u32) {
        self.connected.session.select_monitor(id);
    }

    pub fn set_quality(&self, quality: Quality) {
        self.connected.session.set_quality(quality.video());
    }

    pub fn request_keyframe(&self) {
        self.connected.session.request_keyframe();
    }

    /// The switch "Sound". It is on at first.
    pub fn set_sound(&self, on: bool) {
        self.change_sound(|sound| sound.is_on = on);
    }

    /// The switch "Share the clipboard". It is for copied files too.
    pub fn set_clipboard_sync(&self, on: bool) {
        match self.files() {
            Some(files) => files.share_clipboard(on),
            None => self.connected.session.set_clipboard_sync(on),
        }
    }

    // ------------------------------------------------------------ copy and paste of files

    /// Ask this before the person chooses files. If they could not be pasted, a line that comes
    /// through `AppListener.file` says why.
    pub fn can_offer_files(&self) -> bool {
        self.files().is_some_and(SessionFiles::can_offer)
    }

    /// The person chose these files on this phone. Their line has the button "Paste".
    pub fn offer_files(&self, files: Vec<ChosenFile>) {
        // Also without a clipboard: then they are closed at once.
        let files = files.into_iter().map(|file| file.into_core(&self.runtime));
        let files = files.collect();
        if let Some(session) = self.files() {
            session.offer(files);
        }
    }

    /// The button "Paste": pastes the chosen files into the program in front on the other device.
    pub fn paste_files(&self) {
        self.files().inspect(|files| files.paste());
    }

    /// The button "Save": saves the files that were copied on the other device. `free_bytes` is the
    /// room on this phone, if the app knows it.
    pub fn save_files(&self, free_bytes: Option<u64>) {
        self.files().inspect(|files| files.save(free_bytes));
    }

    /// Sends a file to the other device. Blocks until it is there; call it from a background
    /// thread. `AppListener.file` tells how far it is.
    pub fn send_file(&self, path: String) -> Result<(), FfiError> {
        ensure_platform_thread()?;
        let sending = cdrp_app::send_file(&self.connected.session, Path::new(&path));
        Ok(self.runtime.block_on(sending)?)
    }

    /// Stops a file to or from the other device.
    pub fn stop_file(&self, file_id: String) {
        if !self.files().is_some_and(|files| files.stop(&file_id)) {
            cdrp_app::stop_file(&self.connected.session, &file_id);
        }
    }
}

/// The one connection a phone shows at a time: the attempt being made, then its session.
/// Starting a new connection, or stopping, ends the one before. Shared by Android and iOS,
/// so neither app has to keep track of old attempts.
#[derive(Debug, Default)]
pub(crate) struct Viewing {
    current: Mutex<Current>,
    /// Changes only while `current` is locked.
    is_app_hidden: AtomicBool,
}

#[derive(Debug, Default)]
struct Current {
    /// Fires when this connection is stopped or replaced. Its screen hears nothing after that.
    attempt: Option<CancellationToken>,
    session: Option<Arc<RemoteSession>>,
}

impl Viewing {
    /// Ends the connection there was, if any, and starts a new attempt.
    pub fn begin(&self) -> CancellationToken {
        let attempt = CancellationToken::new();
        self.replace(Current {
            attempt: Some(attempt.clone()),
            session: None,
        });
        attempt
    }

    /// Keeps the session that `attempt` made, or says why there is none.
    ///
    /// An attempt that was stopped meanwhile is `Cancelled`, however it went: its page is gone,
    /// or already shows a newer connection.
    pub fn finish(
        &self,
        attempt: &CancellationToken,
        result: Result<RemoteSession, ConnectFailure>,
    ) -> Connection {
        let mut current = self.current();
        if attempt.is_cancelled() {
            drop(current);
            if let Ok(session) = result {
                session.connected.session.disconnect();
            }
            return Connection::Cancelled;
        }
        match result {
            Ok(session) => {
                let session = Arc::new(session);
                let is_visible = !self.is_app_hidden.load(Ordering::Relaxed);
                session.change_sound(|sound| sound.is_app_visible = is_visible);
                current.session = Some(Arc::clone(&session));
                Connection::Started { session }
            }
            Err(ConnectFailure::Note(note)) => Connection::Refused { note: *note },
            Err(ConnectFailure::Cancelled) => Connection::Cancelled,
        }
    }

    pub fn session(&self) -> Option<Arc<RemoteSession>> {
        self.current().session.clone()
    }

    pub fn set_visible(&self, is_visible: bool) {
        let current = self.current();
        self.is_app_hidden.store(!is_visible, Ordering::Relaxed);
        if let Some(session) = &current.session {
            session.change_sound(|sound| sound.is_app_visible = is_visible);
        }
    }

    /// Ends the connection being made, or the session being shown.
    pub fn stop(&self) {
        self.replace(Current::default());
    }

    fn replace(&self, next: Current) {
        let previous = {
            let mut current = self.current();
            let previous = std::mem::replace(&mut *current, next);
            // Cancelled while locked, so `finish` can never accept a replaced attempt.
            if let Some(attempt) = &previous.attempt {
                attempt.cancel();
            }
            previous
        };
        if let Some(session) = previous.session {
            session.connected.session.disconnect();
        }
    }

    fn current(&self) -> MutexGuard<'_, Current> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::Platform;
    use cdrp_presentation::{Brand, LocalClock, LocalTime, NoteKind, Presenter};

    struct NoClock;

    impl LocalClock for NoClock {
        fn now(&self) -> u64 {
            0
        }
        fn local(&self, _: u64) -> LocalTime {
            unreachable!("this note has no time in it")
        }
    }

    fn unreachable_device() -> Result<RemoteSession, ConnectFailure> {
        let presenter = Presenter::new(Brand::default(), Platform::Ios, Arc::new(NoClock));
        let note = presenter.note(NoteKind::Unreachable, "Studio", None);
        Err(ConnectFailure::Note(Box::new(note)))
    }

    #[test]
    fn an_attempt_that_fails_after_it_was_stopped_shows_nothing() {
        let viewing = Viewing::default();
        let stopped = viewing.begin();
        viewing.stop();
        let replaced = viewing.begin();
        let newest = viewing.begin();
        for attempt in [stopped, replaced] {
            assert!(matches!(
                viewing.finish(&attempt, unreachable_device()),
                Connection::Cancelled
            ));
        }
        assert!(matches!(
            viewing.finish(&newest, unreachable_device()),
            Connection::Refused { note } if note.kind == NoteKind::Unreachable
        ));
    }
}
