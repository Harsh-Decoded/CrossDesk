use std::path::Path;
use std::sync::{Arc, Mutex};

use cdrp_application::CancellationToken;
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{InputEvent, VideoSettings};
use cdrp_storage::open_outgoing_file;

use crate::error::FfiError;
use crate::types::{FfiInputEvent, FfiMonitor, FfiPeer, FfiQuality, FfiSessionInfo};

/// A connected viewer session, controlled from Kotlin or Swift.
#[derive(Debug, uniffi::Object)]
pub struct RemoteSession {
    session: ViewerSession,
    runtime: tokio::runtime::Handle,
}

impl RemoteSession {
    pub(crate) fn new(session: ViewerSession, runtime: tokio::runtime::Handle) -> Self {
        Self { session, runtime }
    }

    /// Apps end sessions with `CrossDeskCore::disconnect`, which also silences the listener.
    pub(crate) fn disconnect(&self) {
        self.session.disconnect();
    }
}

#[uniffi::export]
impl RemoteSession {
    pub fn info(&self) -> FfiSessionInfo {
        FfiSessionInfo {
            session_id: self.session.session_id().to_string(),
            host: FfiPeer::from(self.session.host()),
            monitors: self
                .session
                .monitors()
                .iter()
                .map(FfiMonitor::from)
                .collect(),
            permissions: self.session.permissions().into(),
            short_auth_code: self.session.short_auth_code().to_owned(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.session.is_active()
    }

    /// Returns `false` when the event was dropped (not allowed or session closed).
    pub fn send_input(&self, event: FfiInputEvent) -> Result<bool, FfiError> {
        Ok(self.session.send_input(InputEvent::try_from(event)?))
    }

    pub fn select_monitor(&self, monitor_id: u32) {
        self.session.select_monitor(monitor_id);
    }

    pub fn set_quality(&self, quality: FfiQuality) {
        let settings = match quality {
            FfiQuality::Smooth => VideoSettings::clamped(60, 6_000),
            FfiQuality::Balanced => VideoSettings::clamped(30, 8_000),
            FfiQuality::Sharp => VideoSettings::clamped(24, 20_000),
        };
        self.session.set_quality(settings);
    }

    pub fn request_keyframe(&self) {
        self.session.request_keyframe();
    }

    pub fn set_clipboard_sync(&self, enabled: bool) {
        self.session.set_clipboard_sync(enabled);
    }

    /// Sends a local file to the host. Blocks until done; call from a background thread.
    pub fn send_file(&self, path: String) -> Result<(), FfiError> {
        if tokio::runtime::Handle::try_current().is_ok() {
            return Err(FfiError::Invalid(
                "Call this from a background thread.".to_owned(),
            ));
        }
        self.runtime.block_on(async {
            let file = open_outgoing_file(Path::new(&path))
                .await
                .map_err(FfiError::failed)?;
            self.session.send_file(file).await.map_err(FfiError::failed)
        })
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
    /// Fires when this connection is stopped or replaced.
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
    pub fn keep(
        &self,
        attempt: &CancellationToken,
        session: Arc<RemoteSession>,
    ) -> Result<Arc<RemoteSession>, FfiError> {
        let Ok(mut current) = self.current.lock() else {
            session.disconnect();
            return Err(FfiError::Failed("viewer state is unavailable".to_owned()));
        };
        if attempt.is_cancelled() {
            drop(current);
            session.disconnect();
            return Err(FfiError::Cancelled);
        }
        current.session = Some(Arc::clone(&session));
        Ok(session)
    }

    /// Ends the connection being made, or the session being shown.
    pub fn stop(&self) {
        self.replace(Current::default());
    }

    fn replace(&self, next: Current) {
        let previous = match self.current.lock() {
            Ok(mut current) => {
                let previous = std::mem::replace(&mut *current, next);
                // Cancelled while locked, so `keep` can never accept a replaced attempt.
                if let Some(attempt) = &previous.attempt {
                    attempt.cancel();
                }
                previous
            }
            Err(_) => return,
        };
        if let Some(session) = previous.session {
            session.disconnect();
        }
    }
}
