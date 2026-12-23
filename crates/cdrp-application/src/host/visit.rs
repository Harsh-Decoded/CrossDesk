//! One viewer at this host, from the first message to the last.

use std::sync::Arc;
use std::time::Duration;

use cdrp_domain::{AuthMethod, CloseReason, SessionId};
use cdrp_protocol::StreamKind;
use tokio::sync::{OwnedSemaphorePermit, watch};
use tokio_util::sync::CancellationToken;

use super::admission::{Admission, admit, unix_now};
use super::registry::{ActiveSessionInfo, SessionHandle};
use super::session::{HostSession, close_with_goodbye, open_screen};
use super::{HostContext, MAX_SESSIONS};
use crate::control::{ControlReader, ControlWriter};
use crate::ports::{AuditEvent, HostEvent, IncomingStream, PeerConnection};

const FIRST_STREAM_TIMEOUT: Duration = Duration::from_secs(10);
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

pub(super) struct Visit {
    pub context: Arc<HostContext>,
    pub connection: Arc<dyn PeerConnection>,
    /// Fires when nobody may be here any more: whoever is here is told so, and leaves.
    pub closing: CancellationToken,
}

impl Visit {
    /// `admission_slot` is kept while the viewer signs in.
    pub(super) async fn run(self, admission_slot: OwnedSemaphorePermit) {
        let Some((mut reader, writer)) = self.control_stream().await else {
            // While the door closes this is nobody's fault, and there is no reason to name.
            if !self.closing.is_cancelled() {
                self.connection.close(CloseReason::ProtocolViolation);
            }
            return;
        };
        let reason = self.share_screen(&mut reader, writer, admission_slot).await;
        // The viewer closes the connection after it read why. Closing it here at once could lose
        // that message, and so could dropping the reader while the viewer still sends.
        let _ = tokio::time::timeout(FLUSH_TIMEOUT, self.connection.closed()).await;
        self.connection.close(reason);
    }

    async fn control_stream(&self) -> Option<(ControlReader, ControlWriter)> {
        let first = tokio::time::timeout(FIRST_STREAM_TIMEOUT, self.connection.accept_stream());
        match self.closing.run_until_cancelled(first).await {
            Some(Ok(Ok(IncomingStream::Bidirectional {
                kind: StreamKind::Control,
                send,
                recv,
            }))) => Some((ControlReader::new(recv), ControlWriter::new(send))),
            _ => None,
        }
    }

    /// Lets the viewer in and shows the screen. Returns why that ended, after telling the viewer.
    async fn share_screen(
        &self,
        reader: &mut ControlReader,
        mut writer: ControlWriter,
        admission_slot: OwnedSemaphorePermit,
    ) -> CloseReason {
        let admission = match admit(self, reader, &mut writer).await {
            Ok(admission) => admission,
            Err(reason) => {
                writer.finish().await;
                return reason;
            }
        };
        // Nobody is told about the session until the screen is really shared.
        let screen = match open_screen(self).await {
            Ok(screen) => screen,
            Err(reason) => {
                self.record_screen_not_shared(&admission, reason);
                return close_with_goodbye(writer, reason).await;
            }
        };
        // Viewers still waiting for the screen count as signing in, so they cannot pile up.
        drop(admission_slot);
        // Much can happen while a screen is chosen: others came in, or nobody may any more.
        if self.closing.is_cancelled() {
            return close_with_goodbye(writer, CloseReason::HostDisconnected).await;
        }
        if self.context.registry.count() >= MAX_SESSIONS {
            return close_with_goodbye(writer, CloseReason::Busy).await;
        }
        let session = self.start_session(admission);
        session.run(reader, writer, screen).await
    }

    /// The viewer did sign in: that belongs in the activity log even without a session.
    fn record_screen_not_shared(&self, admission: &Admission, reason: CloseReason) {
        self.context.deps.audit.record(AuditEvent::ScreenNotShared {
            viewer: admission.viewer.fingerprint,
            viewer_name: admission.viewer.name.as_str().to_owned(),
            address: self.connection.peer_address().to_string(),
            method: admission.method,
            reason,
        });
    }

    /// Puts the session into the live list, logs it and tells the UI.
    fn start_session(&self, admission: Admission) -> HostSession {
        let Admission {
            viewer,
            method,
            permissions,
        } = admission;
        let context = &self.context;
        let session_id = SessionId::new();
        let (permissions_tx, mut permissions_rx) = watch::channel(permissions);
        let (close_tx, close_rx) = watch::channel(None);
        let mut info = ActiveSessionInfo {
            session_id,
            viewer: viewer.clone(),
            method,
            permissions,
            address: self.connection.peer_address().to_string(),
            started_unix: unix_now(),
        };
        context.registry.insert(SessionHandle {
            info: info.clone(),
            connection: Arc::clone(&self.connection),
            permissions: permissions_tx,
            close: close_tx,
        });
        // A setting that changed since the answer reached only sessions that were in the list.
        context.registry.cap_all(context.policy().permission_cap());
        info.permissions = *permissions_rx.borrow_and_update();

        if method == AuthMethod::TrustedDevice {
            context
                .deps
                .trust
                .mark_seen(&viewer.fingerprint, unix_now());
        }
        context.deps.audit.record(AuditEvent::SessionStarted {
            session_id,
            viewer: viewer.fingerprint,
            viewer_name: viewer.name.as_str().to_owned(),
            address: info.address.clone(),
            method,
            permissions: info.permissions,
        });
        let started = HostEvent::SessionStarted(info);
        context.deps.observer.on_host_event(started);

        HostSession {
            context: Arc::clone(context),
            connection: Arc::clone(&self.connection),
            session_id,
            viewer,
            permissions: permissions_rx,
            close_requests: close_rx,
            closing: self.closing.clone(),
        }
    }
}
