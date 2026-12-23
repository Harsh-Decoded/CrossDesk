//! Viewer use cases: connect to a host and control it.

mod connect;
mod session;
mod sound;

use std::sync::{Arc, RwLock};

use cdrp_domain::{CloseReason, DeviceName, Permission};

pub use connect::{ConnectError, ConnectRequest, ViewerCredentials};
pub use session::{ViewerOutputs, ViewerSession};
pub use sound::ViewerSound;

use self::session::SessionParts;
use crate::CancellationToken;
use crate::ports::{ClipboardPort, Dialer, DownloadStore};

pub struct ViewerDependencies {
    pub dialer: Arc<dyn Dialer>,
    pub device_name: DeviceName,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    /// Without it this device does not ask to hear a host.
    pub sound: Option<ViewerSound>,
    pub downloads: Arc<dyn DownloadStore>,
}

impl std::fmt::Debug for ViewerDependencies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewerDependencies")
            .field("device_name", &self.device_name)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct ViewerService {
    deps: Arc<ViewerDependencies>,
    /// The name that other devices see in the next connection.
    device_name: Arc<RwLock<DeviceName>>,
}

impl ViewerService {
    pub fn new(deps: ViewerDependencies) -> Self {
        Self {
            device_name: Arc::new(RwLock::new(deps.device_name.clone())),
            deps: Arc::new(deps),
        }
    }

    pub fn rename(&self, name: DeviceName) {
        if let Ok(mut current) = self.device_name.write() {
            *current = name;
        }
    }

    fn device_name(&self) -> DeviceName {
        match self.device_name.read() {
            Ok(name) => name.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Connects, authenticates and starts a session.
    ///
    /// When `cancel` fires the connection is closed at once, so the host stops waiting and
    /// closes any question it is still showing (an "Allow" prompt, a screen-sharing dialog).
    pub async fn connect(
        &self,
        mut request: ConnectRequest,
        outputs: ViewerOutputs,
        cancel: &CancellationToken,
    ) -> Result<ViewerSession, ConnectError> {
        if self.deps.sound.is_none() {
            let without_sound = request.requested_permissions.without(Permission::Sound);
            request.requested_permissions = without_sound;
        }
        let connection = tokio::select! {
            dialed = self.deps.dialer.dial(request.address) => dialed?,
            () = cancel.cancelled() => return Err(ConnectError::Cancelled),
        };
        let device_name = self.device_name();
        let handshake = tokio::select! {
            result = connect::handshake(
                &connection,
                &request,
                &device_name,
                outputs.events.as_ref(),
            ) => result,
            () = cancel.cancelled() => Err(ConnectError::Cancelled),
        };
        // Cancelled just as it succeeded is still cancelled: never hand back the session.
        let handshake = if cancel.is_cancelled() {
            Err(ConnectError::Cancelled)
        } else {
            handshake
        };
        let established = match handshake {
            Ok(established) => established,
            Err(error) => {
                connection.close(CloseReason::ViewerDisconnected);
                self.deps.dialer.flush_closed().await;
                return Err(error);
            }
        };
        Ok(ViewerSession::start(SessionParts {
            connection,
            established,
            outputs,
            clipboard: self.deps.clipboard.clone(),
            sound: self.deps.sound.clone(),
            downloads: Arc::clone(&self.deps.downloads),
        }))
    }
}
