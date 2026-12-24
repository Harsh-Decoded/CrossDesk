//! One viewer at this host, from the first message to the last.

use std::sync::Arc;
use std::time::Duration;

use cdrp_domain::{AuthMethod, CloseReason, SessionId};
use cdrp_protocol::StreamKind;
use tokio::sync::{OwnedSemaphorePermit, watch};
use tokio_util::sync::CancellationToken;

use super::admission::{Admission, admit, unix_now};
use super::registry::{ActiveSessionInfo, SessionHandle};
use super::session::{HostSession, open_screen};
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
                writer.say_goodbye(reason).await;
                return reason;
            }
        };
        // Viewers still waiting for the screen count as signing in, so they cannot pile up.
        drop(admission_slot);
        // Much can happen while a screen is chosen: others came in, or nobody may any more.
        if self.closing.is_cancelled() {
            writer.say_goodbye(CloseReason::HostDisconnected).await;
            return CloseReason::HostDisconnected;
        }
        match self.start_session(admission) {
            Ok(session) => session.run(reader, writer, screen).await,
            Err(reason) => {
                writer.say_goodbye(reason).await;
                reason
            }
        }
    }

    /// The viewer did sign in: that belongs in the activity log even without a session.
    fn record_screen_not_shared(&self, admission: &Admission, reason: CloseReason) {
        self.context.deps.audit.record(AuditEvent::ScreenNotShared {
            viewer: admission.viewer.fingerprint,
            viewer_name: admission.viewer.name.as_str().to_owned(),
            address: self.connection.peer_address().to_string(),
            method: admission.entry.method(),
            reason,
        });
    }

    /// Puts the session into the live list, logs it and tells the UI. Returns why not, if this
    /// viewer may not come in any more.
    fn start_session(&self, admission: Admission) -> Result<HostSession, CloseReason> {
        let Admission {
            viewer,
            entry,
            permissions,
            copied_files,
            requested,
        } = admission;
        let method = entry.method();
        let context = &self.context;
        let session_id = SessionId::new();
        let (permissions_tx, mut permissions_rx) = watch::channel(permissions);
        let (close_tx, close_rx) = watch::channel(None);
        let mut info = ActiveSessionInfo {
            session_id,
            viewer: viewer.clone(),
            method,
            permissions,
            requested,
            address: self.connection.peer_address().to_string(),
            started_unix: unix_now(),
        };
        let handle = SessionHandle {
            info: info.clone(),
            connection: Arc::clone(&self.connection),
            permissions: permissions_tx,
            close: close_tx,
        };
        if !context.registry.insert(handle, MAX_SESSIONS) {
            return Err(CloseReason::Busy);
        }
        // What changed since the answer reached only sessions that were in the list. From here on
        // this one is in it, so nothing is missed.
        if let Err(reason) = context.check_still_welcome(&viewer, &entry) {
            context.registry.remove(&session_id);
            return Err(reason);
        }
        context.registry.cap_all(context.permission_cap());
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

        Ok(HostSession {
            context: Arc::clone(context),
            connection: Arc::clone(&self.connection),
            session_id,
            viewer,
            permissions: permissions_rx,
            copied_files,
            close_requests: close_rx,
            closing: self.closing.clone(),
        })
    }
}
