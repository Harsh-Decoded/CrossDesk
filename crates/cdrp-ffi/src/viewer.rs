//! This phone at another device. It shows one connection at a time.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use cdrp_app::Connected;
use cdrp_application::CancellationToken;
use cdrp_domain::InputEvent;
use cdrp_presentation::{Note, Quality, RemoteScreen};
use tokio::runtime::Handle;

use crate::ensure_platform_thread;
use crate::error::FfiError;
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

/// A session with another device, controlled from Kotlin or Swift. `CrossDeskCore.disconnect`
/// ends it.
#[derive(Debug, uniffi::Object)]
pub struct RemoteSession {
    connected: Connected,
    runtime: Handle,
}

impl RemoteSession {
    pub(crate) fn new(connected: Connected, runtime: Handle) -> Self {
        Self { connected, runtime }
    }
}

#[uniffi::export]
impl RemoteSession {
    /// The other device, with what may be done there now.
    pub fn remote(&self) -> RemoteScreen {
        RemoteScreen {
            rights: self.connected.session.permissions().into(),
            ..self.connected.remote.clone()
        }
    }

    pub fn is_active(&self) -> bool {
        self.connected.session.is_active()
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

    pub fn set_clipboard_sync(&self, on: bool) {
        self.connected.session.set_clipboard_sync(on);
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
        cdrp_app::stop_file(&self.connected.session, &file_id);
    }
}

/// The one connection a phone shows at a time: the attempt being made, then its session.
/// Starting a new connection, or stopping, ends the one before. Shared by Android and iOS,
/// so neither app has to keep track of old attempts.
#[derive(Debug, Default)]
pub(crate) struct Viewing {
    current: Mutex<Current>,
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

    /// Keeps the session that `attempt` made, unless the attempt was stopped meanwhile.
    pub fn keep(&self, attempt: &CancellationToken, session: RemoteSession) -> Connection {
        let mut current = self.current();
        if attempt.is_cancelled() {
            drop(current);
            session.connected.session.disconnect();
            return Connection::Cancelled;
        }
        let session = Arc::new(session);
        current.session = Some(Arc::clone(&session));
        Connection::Started { session }
    }

    /// Ends the connection being made, or the session being shown.
    pub fn stop(&self) {
        self.replace(Current::default());
    }

    fn replace(&self, next: Current) {
        let previous = {
            let mut current = self.current();
            let previous = std::mem::replace(&mut *current, next);
            // Cancelled while locked, so `keep` can never accept a replaced attempt.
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
