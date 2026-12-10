//! Viewer use cases: connect to a host and control it.

mod connect;
mod session;

use std::sync::Arc;

use cdrp_domain::{CloseReason, DeviceName};

pub use connect::{ConnectError, ConnectRequest, ViewerCredentials};
pub use session::{ViewerOutputs, ViewerSession};

use self::session::SessionParts;
use crate::CancellationToken;
use crate::ports::{ClipboardPort, Dialer, DownloadStore};

pub struct ViewerDependencies {
    pub dialer: Arc<dyn Dialer>,
    pub device_name: DeviceName,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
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
}

impl ViewerService {
    pub fn new(deps: ViewerDependencies) -> Self {
        Self {
            deps: Arc::new(deps),
        }
    }

    /// Connects, authenticates and starts a session.
    ///
    /// When `cancel` fires the connection is closed at once, so the host stops waiting and
    /// closes any question it is still showing (an "Allow" prompt, a screen-sharing dialog).
    pub async fn connect(
        &self,
        request: ConnectRequest,
        outputs: ViewerOutputs,
        cancel: &CancellationToken,
    ) -> Result<ViewerSession, ConnectError> {
        let connection = tokio::select! {
            dialed = self.deps.dialer.dial(request.address) => dialed?,
            () = cancel.cancelled() => return Err(ConnectError::Cancelled),
        };
        let handshake = tokio::select! {
            result = connect::handshake(
                &connection,
                &request,
                &self.deps.device_name,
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
                return Err(error);
            }
        };
        Ok(ViewerSession::start(SessionParts {
            connection,
            established,
            outputs,
            clipboard: self.deps.clipboard.clone(),
            downloads: Arc::clone(&self.deps.downloads),
        }))
    }
}
