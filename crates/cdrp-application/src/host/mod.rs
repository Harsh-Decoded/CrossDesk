//! Host use cases: accept viewers, authorize them and run their sessions.

mod admission;
mod policy;
mod registry;
mod session;

use std::net::IpAddr;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    AuthThrottle, CloseReason, DeviceFingerprint, Permission, PermissionSet, SessionId, TransferId,
    TrustedDevice,
};
use cdrp_protocol::StreamKind;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};

pub use policy::HostPolicy;
pub use registry::ActiveSessionInfo;

use self::admission::{admit, unix_now};
use self::registry::{SessionHandle, SessionRegistry};
use self::session::{HostSession, close_with_goodbye, open_screen};
use crate::control::{ControlReader, ControlWriter};
use crate::error::SessionError;
use crate::ports::{
    AuditEvent, AuditLog, ChangedSetting, ClipboardPort, ConsentPrompt, DownloadStore, HostEvent,
    HostObserver, IncomingStream, InputInjector, Listener, OutgoingFile, PeerConnection,
    StorageError, TrustStore, VideoSourceFactory,
};
use crate::transfer::{RunningTransfers, TransferContext, send_file};

const FIRST_STREAM_TIMEOUT: Duration = Duration::from_secs(10);
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_SESSIONS: usize = 4;
const MAX_PENDING_ADMISSIONS: usize = 8;

/// Adapters the host needs. Built once by the app (composition root).
pub struct HostDependencies {
    pub video: Arc<dyn VideoSourceFactory>,
    pub input: Arc<dyn InputInjector>,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    pub consent: Arc<dyn ConsentPrompt>,
    pub trust: Arc<dyn TrustStore>,
    pub downloads: Arc<dyn DownloadStore>,
    pub audit: Arc<dyn AuditLog>,
    pub observer: Arc<dyn HostObserver>,
}

impl std::fmt::Debug for HostDependencies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostDependencies").finish_non_exhaustive()
    }
}

pub(crate) struct HostContext {
    deps: HostDependencies,
    policy: RwLock<HostPolicy>,
    throttle: Mutex<AuthThrottle<IpAddr>>,
    registry: SessionRegistry,
    transfers: Arc<RunningTransfers>,
    /// Limits viewers that are still signing in, so nobody can exhaust the host.
    admissions: Arc<Semaphore>,
    /// Only one consent prompt is shown at a time.
    consent_prompt: tokio::sync::Mutex<()>,
}

impl HostContext {
    fn policy(&self) -> HostPolicy {
        match self.policy.read() {
            Ok(policy) => policy.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn transfer_context(
        &self,
        session_id: SessionId,
        direction: TransferDirection,
    ) -> TransferContext {
        let observer = Arc::clone(&self.deps.observer);
        TransferContext {
            session_id,
            direction,
            running: Arc::clone(&self.transfers),
            on_update: Arc::new(move |update| observer.on_host_event(HostEvent::Transfer(update))),
        }
    }
}

/// Entry point for everything the host side does.
#[derive(Clone)]
pub struct HostService {
    context: Arc<HostContext>,
}

impl std::fmt::Debug for HostService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostService").finish_non_exhaustive()
    }
}

impl HostService {
    pub fn new(deps: HostDependencies, policy: HostPolicy) -> Self {
        Self {
            context: Arc::new(HostContext {
                deps,
                policy: RwLock::new(policy),
                throttle: Mutex::new(AuthThrottle::new()),
                registry: SessionRegistry::default(),
                transfers: Arc::default(),
                admissions: Arc::new(Semaphore::new(MAX_PENDING_ADMISSIONS)),
                consent_prompt: tokio::sync::Mutex::new(()),
            }),
        }
    }

    pub fn policy(&self) -> HostPolicy {
        self.context.policy()
    }

    /// Applies new settings. Running sessions lose permissions that are now switched off.
    pub fn update_policy(&self, policy: HostPolicy) {
        let cap = policy.permission_cap();
        for setting in self.context.policy().changes_to(&policy) {
            self.record_change(setting);
        }
        if let Ok(mut current) = self.context.policy.write() {
            *current = policy;
        }
        self.context.registry.cap_all(cap);
    }

    /// Writes a changed setting into the activity log. Changes of the policy are written by
    /// [`Self::update_policy`]; the app reports those that are not part of it.
    pub fn record_change(&self, setting: ChangedSetting) {
        self.context
            .deps
            .audit
            .record(AuditEvent::SettingsChanged { setting });
    }

    /// Accepts viewers until the listener shuts down.
    pub async fn serve(&self, listener: Arc<dyn Listener>) {
        while let Some(accepted) = listener.accept().await {
            let connection = match accepted {
                Ok(connection) => connection,
                Err(error) => {
                    tracing::debug!(%error, "incoming connection failed");
                    continue;
                }
            };
            let admission_slot = Arc::clone(&self.context.admissions).try_acquire_owned();
            let Ok(admission_slot) = admission_slot else {
                connection.close(CloseReason::HostDisconnected);
                continue;
            };
            if self.context.registry.count() >= MAX_SESSIONS {
                connection.close(CloseReason::HostDisconnected);
                continue;
            }
            tokio::spawn(handle_connection(
                Arc::clone(&self.context),
                connection,
                admission_slot,
            ));
        }
        self.end_all_sessions();
    }

    pub fn sessions(&self) -> Vec<ActiveSessionInfo> {
        self.context.registry.list()
    }

    pub fn end_session(&self, session_id: &SessionId) -> bool {
        self.context
            .registry
            .close(session_id, CloseReason::HostDisconnected)
    }

    pub fn end_all_sessions(&self) {
        self.context
            .registry
            .close_where(CloseReason::HostDisconnected, |_| true);
    }

    /// Changes what a running session may do. Viewing the screen is always kept.
    pub fn set_session_permissions(
        &self,
        session_id: &SessionId,
        permissions: PermissionSet,
    ) -> bool {
        let capped = permissions
            .intersect(self.context.policy().permission_cap())
            .with(Permission::ViewScreen);
        self.context.registry.set_permissions(session_id, capped)
    }

    pub fn trusted_devices(&self) -> Vec<TrustedDevice> {
        self.context.deps.trust.list()
    }

    /// Removes a device from the trusted list and ends its sessions.
    pub fn revoke_device(&self, fingerprint: &DeviceFingerprint) -> Result<bool, StorageError> {
        let name = self
            .context
            .deps
            .trust
            .find(fingerprint)
            .map(|trusted| trusted.device.name.to_string())
            .unwrap_or_default();
        let removed = self.context.deps.trust.remove(fingerprint)?;
        self.context
            .registry
            .close_device(fingerprint, CloseReason::DeviceRevoked);
        if removed {
            self.context.deps.audit.record(AuditEvent::DeviceRevoked {
                device: *fingerprint,
                name,
            });
        }
        Ok(removed)
    }

    /// Sends a file from the host to the viewer of a session.
    pub async fn send_file(
        &self,
        session_id: &SessionId,
        file: OutgoingFile,
    ) -> Result<(), SessionError> {
        let (connection, permissions) = self
            .context
            .registry
            .connection(session_id)
            .ok_or(SessionError::UnknownSession)?;
        if !permissions.allows(Permission::FileTransfer) {
            return Err(SessionError::NotPermitted);
        }
        let context = self
            .context
            .transfer_context(*session_id, TransferDirection::Download);
        send_file(connection.as_ref(), file, &context).await
    }

    /// Stops a file that is coming in or going out. Returns `false` if it is already over.
    pub fn stop_transfer(&self, transfer_id: &TransferId) -> bool {
        self.context.transfers.stop(transfer_id)
    }
}

async fn handle_connection(
    context: Arc<HostContext>,
    connection: Arc<dyn PeerConnection>,
    admission_slot: OwnedSemaphorePermit,
) {
    let first = tokio::time::timeout(FIRST_STREAM_TIMEOUT, connection.accept_stream()).await;
    let Ok(Ok(IncomingStream::Bidirectional {
        kind: StreamKind::Control,
        send,
        recv,
    })) = first
    else {
        connection.close(CloseReason::ProtocolViolation);
        return;
    };
    let mut reader = ControlReader::new(recv);
    let mut writer = ControlWriter::new(send);

    let admitted = admit(&context, connection.as_ref(), &mut reader, &mut writer).await;
    let admission = match admitted {
        Ok(admission) => admission,
        Err(reason) => {
            writer.finish().await;
            let _ = tokio::time::timeout(FLUSH_TIMEOUT, connection.closed()).await;
            connection.close(reason);
            return;
        }
    };
    // Nobody is told about the session until the screen is really shared.
    let screen = match open_screen(&context, connection.as_ref()).await {
        Ok(screen) => screen,
        Err(reason) => {
            // The viewer did sign in: that belongs in the activity log even without a session.
            context.deps.audit.record(AuditEvent::ScreenNotShared {
                viewer: admission.viewer.fingerprint,
                viewer_name: admission.viewer.name.as_str().to_owned(),
                address: connection.peer_address().to_string(),
                method: admission.method,
                reason,
            });
            close_with_goodbye(writer, reason).await;
            let _ = tokio::time::timeout(FLUSH_TIMEOUT, connection.closed()).await;
            connection.close(reason);
            return;
        }
    };
    // Viewers still waiting for the screen count as signing in, so they cannot pile up.
    drop(admission_slot);
    // Others may have started while this one waited for its screen.
    if context.registry.count() >= MAX_SESSIONS {
        close_with_goodbye(writer, CloseReason::HostDisconnected).await;
        connection.close(CloseReason::HostDisconnected);
        return;
    }

    let session_id = SessionId::new();
    let (permissions_tx, permissions_rx) = watch::channel(admission.permissions);
    let (close_tx, close_rx) = watch::channel(None);
    let info = ActiveSessionInfo {
        session_id,
        viewer: admission.viewer.clone(),
        method: admission.method,
        permissions: admission.permissions,
        address: connection.peer_address().to_string(),
        started_unix: unix_now(),
    };
    context.registry.insert(SessionHandle {
        info: info.clone(),
        connection: Arc::clone(&connection),
        permissions: permissions_tx,
        close: close_tx,
    });
    if admission.method == cdrp_domain::AuthMethod::TrustedDevice {
        context
            .deps
            .trust
            .mark_seen(&admission.viewer.fingerprint, unix_now());
    }
    context.deps.audit.record(AuditEvent::SessionStarted {
        session_id,
        viewer: admission.viewer.fingerprint,
        viewer_name: admission.viewer.name.as_str().to_owned(),
        address: info.address.clone(),
        method: admission.method,
        permissions: admission.permissions,
    });
    context
        .deps
        .observer
        .on_host_event(HostEvent::SessionStarted {
            session_id,
            viewer: admission.viewer.clone(),
            method: admission.method,
            permissions: admission.permissions,
        });

    let session = HostSession {
        context: Arc::clone(&context),
        connection: Arc::clone(&connection),
        session_id,
        viewer: admission.viewer.clone(),
        permissions: permissions_rx,
        close_requests: close_rx,
    };
    let reason = session.run(reader, writer, screen).await;

    let _ = tokio::time::timeout(FLUSH_TIMEOUT, connection.closed()).await;
    connection.close(reason);
}
