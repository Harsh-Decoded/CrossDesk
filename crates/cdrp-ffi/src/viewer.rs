use std::path::Path;
use std::sync::Arc;

use cdrp_application::CancellationToken;
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{InputEvent, VideoSettings};
use cdrp_storage::open_outgoing_file;

use crate::error::FfiError;
use crate::types::{FfiInputEvent, FfiMonitor, FfiPeer, FfiQuality, FfiSessionInfo};

/// One try at connecting. Call `cancel` when the person gives up: the connection closes at
/// once, so the host closes any question it is still showing ("Allow?", "Share screen?").
#[derive(Debug, Default, uniffi::Object)]
pub struct ConnectAttempt {
    cancel: CancellationToken,
}

#[uniffi::export]
impl ConnectAttempt {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

impl ConnectAttempt {
    pub(crate) fn token(&self) -> &CancellationToken {
        &self.cancel
    }
}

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

    pub fn disconnect(&self) {
        self.session.disconnect();
    }
}
