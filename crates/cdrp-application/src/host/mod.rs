//! Host use cases: accept viewers, authorize them and run their sessions.

mod admission;
mod input;
mod policy;
mod recording;
mod registry;
mod session;
mod sound;
mod visit;

use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    AuthThrottle, CloseReason, DeviceFingerprint, DeviceInfo, Permission, PermissionSet, SessionId,
    TransferId, TrustedDevice,
};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

pub use policy::HostPolicy;
pub use registry::ActiveSessionInfo;

use self::recording::SharedRecording;
use self::registry::SessionRegistry;
use self::sound::SoundSource;
use self::visit::Visit;
use crate::control::GOODBYE_TIME;
use crate::error::SessionError;
use crate::ports::{
    AuditEvent, AuditLog, ClipboardPort, ConsentPrompt, CopiedFilesPorts, DownloadStore, HostEvent,
    HostObserver, InputInjector, Listener, OutgoingFile, PeerConnection, SoundRecorder,
    StorageError, TrustStore, VideoSourceFactory,
};
use crate::sound::SoundPartners;
use crate::transfer::{RunningTransfers, TransferContext, send_file};

const MAX_SESSIONS: usize = 4;
const MAX_PENDING_ADMISSIONS: usize = 8;
/// A session gives up its goodbye after [`GOODBYE_TIME`], and then still names the reason.
const LEAVING_TIME: Duration = GOODBYE_TIME.saturating_add(Duration::from_millis(200));

/// Adapters the host needs. Built once by the app (composition root).
pub struct HostDependencies {
    pub video: Arc<dyn VideoSourceFactory>,
    pub input: Arc<dyn InputInjector>,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    /// Without them, files cannot be copied and pasted.
    pub copied_files: Option<CopiedFilesPorts>,
    /// Without it nobody is offered to hear this device.
    pub sound: Option<HostSound>,
    pub consent: Arc<dyn ConsentPrompt>,
    pub trust: Arc<dyn TrustStore>,
    pub downloads: Arc<dyn DownloadStore>,
    pub audit: Arc<dyn AuditLog>,
    pub observer: Arc<dyn HostObserver>,
}

/// What the host needs to let viewers hear what this device plays.
pub struct HostSound {
    pub recorder: Arc<dyn SoundRecorder>,
    /// The same one that the viewer of this app has.
    pub partners: Arc<SoundPartners>,
}

impl std::fmt::Debug for HostSound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostSound").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for HostDependencies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostDependencies").finish_non_exhaustive()
    }
}

pub(crate) struct HostContext {
    deps: HostDependencies,
    policy: watch::Sender<HostPolicy>,
    throttle: Mutex<AuthThrottle<IpAddr>>,
    registry: SessionRegistry,
    sound: Option<SoundSource>,
    transfers: Arc<RunningTransfers>,
    /// Limits viewers that are still signing in, so nobody can exhaust the host.
    admissions: Arc<Semaphore>,
    /// Only one consent prompt is shown at a time.
    consent_prompt: tokio::sync::Mutex<()>,
}

impl HostContext {
    fn policy(&self) -> HostPolicy {
        self.policy.borrow().clone()
    }

    /// The most that anyone may do here now: what the settings allow and this device can do.
    fn permission_cap(&self) -> PermissionSet {
        let cap = self.policy.borrow().permission_cap();
        if self.sound.is_some() {
            cap
        } else {
            cap.without(Permission::Sound)
        }
    }

    fn record_files(
        &self,
        viewer: &DeviceInfo,
        direction: TransferDirection,
        files: usize,
        bytes: u64,
    ) {
        self.deps.audit.record(AuditEvent::FilesMoved {
            viewer: viewer.fingerprint,
            viewer_name: viewer.name.to_string(),
            direction,
            files,
            bytes,
        });
    }

    fn transfer_context(
        &self,
        session_id: SessionId,
        direction: TransferDirection,
        permissions: watch::Receiver<PermissionSet>,
    ) -> TransferContext {
        let observer = Arc::clone(&self.deps.observer);
        TransferContext {
            session_id,
            direction,
            permissions,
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
        let sound = deps.sound.as_ref().map(|sound| SoundSource {
            recording: SharedRecording::new(Arc::clone(&sound.recorder)),
            partners: Arc::clone(&sound.partners),
        });
        Self {
            context: Arc::new(HostContext {
                deps,
                sound,
                policy: watch::Sender::new(policy),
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
        self.context.policy.send_replace(policy);
        self.context.registry.cap_all(self.context.permission_cap());
    }

    /// Accepts viewers until the listener shuts down.
    pub async fn serve(&self, listener: Arc<dyn Listener>) {
        self.serve_until(listener, CancellationToken::new()).await;
    }

    /// Accepts viewers until `closing` fires. From then on nobody gets in, and everybody who came
    /// in through this listener is told that the session is over. Then the listener shuts down.
    pub async fn serve_until(&self, listener: Arc<dyn Listener>, closing: CancellationToken) {
        let mut visits = JoinSet::new();
        // Visits also end when the listener shuts down by itself.
        let over = closing.child_token();
        loop {
            let accepted = tokio::select! {
                biased;
                () = closing.cancelled() => break,
                accepted = listener.accept() => accepted,
            };
            // Those who left already.
            while visits.try_join_next().is_some() {}
            match accepted {
                Some(Ok(connection)) => self.start_visit(connection, &over, &mut visits),
                Some(Err(error)) => tracing::debug!(%error, "incoming connection failed"),
                None => break,
            }
        }
        over.cancel();
        let everybody_left = async { while visits.join_next().await.is_some() {} };
        let _ = tokio::time::timeout(LEAVING_TIME, everybody_left).await;
        // Whoever does not listen is cut off below. What is left to clean up still runs.
        visits.detach_all();
        listener.shutdown().await;
    }

    fn start_visit(
        &self,
        connection: Arc<dyn PeerConnection>,
        over: &CancellationToken,
        visits: &mut JoinSet<()>,
    ) {
        let slot = Arc::clone(&self.context.admissions).try_acquire_owned();
        let (Ok(slot), true) = (slot, self.context.registry.count() < MAX_SESSIONS) else {
            connection.close(CloseReason::Busy);
            return;
        };
        let visit = Visit {
            context: Arc::clone(&self.context),
            connection,
            closing: over.clone(),
        };
        visits.spawn(visit.run(slot));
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

    /// Changes what a running session may do. Viewing the screen is always kept, and nobody gets
    /// more than their app asked for at the start.
    pub fn set_session_permissions(
        &self,
        session_id: &SessionId,
        permissions: PermissionSet,
    ) -> bool {
        let capped = permissions
            .intersect(self.context.permission_cap())
            .with(Permission::ViewScreen);
        self.context.registry.set_permissions(session_id, capped)
    }

    pub fn trusted_devices(&self) -> Vec<TrustedDevice> {
        self.context.deps.trust.list()
    }

    /// Removes a device from the trusted list and ends its sessions. They end also when the list
    /// cannot be saved: whoever does this wants the device to be gone now.
    pub fn revoke_device(&self, fingerprint: &DeviceFingerprint) -> Result<bool, StorageError> {
        let name = self
            .context
            .deps
            .trust
            .find(fingerprint)
            .map(|trusted| trusted.device.name.to_string())
            .unwrap_or_default();
        let removed = self.context.deps.trust.remove(fingerprint);
        self.context
            .registry
            .close_device(fingerprint, CloseReason::DeviceRevoked);
        let removed = removed?;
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
        let (connection, viewer, permissions) = self
            .context
            .registry
            .connection(session_id)
            .ok_or(SessionError::UnknownSession)?;
        let context =
            self.context
                .transfer_context(*session_id, TransferDirection::Download, permissions);
        let is_empty = file.size == 0;
        let sent = send_file(connection.as_ref(), file, &context).await;
        if sent.bytes > 0 || (is_empty && sent.result.is_ok()) {
            self.context
                .record_files(&viewer, TransferDirection::Download, 1, sent.bytes);
        }
        sent.result
    }

    /// Stops a file that is coming in or going out. Returns `false` if it is already over.
    pub fn stop_transfer(&self, transfer_id: &TransferId) -> bool {
        self.context.transfers.stop(transfer_id)
    }
}
