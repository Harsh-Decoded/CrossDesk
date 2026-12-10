//! `CrossDeskCore`: the one object a mobile app creates. Composition root for mobile.

use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use cdrp_application::host::{HostDependencies, HostService};
use cdrp_application::ports::{ClipboardPort, Listener};
use cdrp_application::viewer::{
    ConnectError, ConnectRequest, ViewerCredentials, ViewerDependencies, ViewerOutputs,
    ViewerService,
};
use cdrp_discovery::{Advertisement, DiscoveryEvent, LanDiscovery};
use cdrp_domain::password_policy::validate_access_password;
use cdrp_domain::{DeviceName, PermissionSet, Platform, SessionId};
use cdrp_security::{DeviceIdentity, PasswordVerifier};
use cdrp_storage::{
    AppPaths, AppSettings, FolderDownloadStore, JsonTrustStore, JsonlAuditLog, SavedHost,
    SavedHostStore, SettingsStore, load_or_create_identity,
};
use cdrp_transport::{QuicDialer, QuicListener, resolve_address};
use zeroize::Zeroizing;

use crate::callbacks::{
    ClipboardBridge, ConsentHandler, ForeignClipboard, ForeignConsent, ForeignHostObserver,
    ForeignInput, ForeignVideoFactory, FrameSourceFactory, HostListener, InputSink, ViewerBridge,
    ViewerListener,
};
use crate::error::FfiError;
use crate::types::{
    FfiAuditRecord, FfiAuthMethod, FfiDevice, FfiHostConfig, FfiHostSession, FfiNearbyDevice,
    FfiPeer, FfiPermissions, FfiSavedHost, FfiTrustedDevice,
};
use crate::viewer::{RemoteSession, Viewing};

const MAX_AUDIT_RECORDS: usize = 1000;

#[uniffi::export(with_foreign)]
pub trait DiscoveryListener: Send + Sync {
    fn on_found(&self, device: FfiNearbyDevice);
    fn on_lost(&self, instance: String);
}

struct Hosting {
    service: HostService,
    listener: Arc<QuicListener>,
}

#[derive(uniffi::Object)]
pub struct CrossDeskCore {
    runtime: tokio::runtime::Runtime,
    settings_store: SettingsStore,
    settings: Mutex<AppSettings>,
    identity: DeviceIdentity,
    viewer: ViewerService,
    clipboard: Option<Arc<dyn ClipboardPort>>,
    downloads: Arc<FolderDownloadStore>,
    saved_hosts: SavedHostStore,
    trust: Arc<JsonTrustStore>,
    audit: Arc<JsonlAuditLog>,
    discovery: Option<LanDiscovery>,
    hosting: Mutex<Option<Hosting>>,
    viewing: Viewing,
}

impl std::fmt::Debug for CrossDeskCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrossDeskCore").finish_non_exhaustive()
    }
}

/// Blocking calls must come from a platform thread, not from a CrossDesk callback.
fn ensure_platform_thread() -> Result<(), FfiError> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(FfiError::Invalid(
            "Call this from a background thread, not from a CrossDesk callback.".to_owned(),
        ));
    }
    Ok(())
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl CrossDeskCore {
    /// Runs async core code from a platform thread.
    fn block_on<F: Future>(&self, future: F) -> Result<F::Output, FfiError> {
        ensure_platform_thread()?;
        Ok(self.runtime.block_on(future))
    }

    fn settings(&self) -> AppSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn store_settings(&self, settings: AppSettings) -> Result<(), FfiError> {
        self.settings_store
            .save(&settings)
            .map_err(FfiError::failed)?;
        if let Some(hosting) = self.hosting.lock().ok().as_ref().and_then(|h| h.as_ref()) {
            hosting.service.update_policy(settings.host_policy());
        }
        if let Ok(mut current) = self.settings.lock() {
            *current = settings;
        }
        Ok(())
    }

    fn host_service(&self) -> Result<HostService, FfiError> {
        self.hosting
            .lock()
            .ok()
            .and_then(|h| h.as_ref().map(|h| h.service.clone()))
            .ok_or_else(|| FfiError::Invalid("Sharing is not turned on.".to_owned()))
    }
}

#[uniffi::export]
impl CrossDeskCore {
    /// Opens (or creates) this device's identity and settings in `data_dir`.
    #[uniffi::constructor]
    pub fn new(
        data_dir: String,
        device_name: String,
        clipboard: Option<Arc<dyn ClipboardBridge>>,
    ) -> Result<Arc<Self>, FfiError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(FfiError::failed)?;
        let paths = AppPaths::in_folder(&PathBuf::from(data_dir));
        let settings_store = SettingsStore::new(paths.settings_file());
        let mut settings = settings_store.load().map_err(FfiError::failed)?;
        if let Ok(name) = DeviceName::new(&device_name) {
            settings.device_name = name.as_str().to_owned();
        }
        let identity = load_or_create_identity(&paths.data_dir).map_err(FfiError::failed)?;
        let downloads = Arc::new(FolderDownloadStore::new(paths.default_downloads.clone()));
        let clipboard: Option<Arc<dyn ClipboardPort>> =
            clipboard.map(|c| Arc::new(ForeignClipboard(c)) as Arc<dyn ClipboardPort>);
        let dialer = runtime
            .block_on(async { QuicDialer::new(&identity) })
            .map_err(FfiError::failed)?;
        let viewer = ViewerService::new(ViewerDependencies {
            dialer: Arc::new(dialer),
            device_name: DeviceName::sanitize_or_default(&settings.device_name),
            clipboard: clipboard.clone(),
            downloads: downloads.clone(),
        });
        let core = Self {
            saved_hosts: SavedHostStore::open(paths.saved_hosts_file())
                .map_err(FfiError::failed)?,
            trust: Arc::new(
                JsonTrustStore::open(paths.trusted_devices_file()).map_err(FfiError::failed)?,
            ),
            audit: Arc::new(JsonlAuditLog::new(paths.audit_log_file())),
            discovery: LanDiscovery::new().ok(),
            runtime,
            settings_store,
            settings: Mutex::new(settings),
            identity,
            viewer,
            clipboard,
            downloads,
            hosting: Mutex::new(None),
            viewing: Viewing::default(),
        };
        Ok(Arc::new(core))
    }

    pub fn device(&self) -> FfiDevice {
        let fingerprint = self.identity.fingerprint();
        FfiDevice {
            device_id: fingerprint.device_id().to_string(),
            fingerprint: fingerprint.to_hex(),
            name: self.settings().device_name,
            platform: Platform::current().as_str().to_owned(),
        }
    }

    pub fn downloads_folder(&self) -> String {
        self.downloads.folder().display().to_string()
    }

    // ---------- viewer ----------

    pub fn saved_hosts(&self) -> Vec<FfiSavedHost> {
        self.saved_hosts
            .list()
            .into_iter()
            .map(|host| FfiSavedHost {
                device_id: host.fingerprint.device_id().to_string(),
                fingerprint: host.fingerprint.to_hex(),
                name: host.name,
                address: host.address,
                platform: host.platform.as_str().to_owned(),
                last_connected_unix: host.last_connected_unix,
            })
            .collect()
    }

    pub fn forget_saved_host(&self, fingerprint: String) -> Result<(), FfiError> {
        let fingerprint = fingerprint
            .parse()
            .map_err(|_| FfiError::Invalid("Unknown device.".to_owned()))?;
        self.saved_hosts
            .remove(&fingerprint)
            .map_err(FfiError::failed)
    }

    pub fn start_discovery(&self, listener: Arc<dyn DiscoveryListener>) -> Result<(), FfiError> {
        let discovery = self
            .discovery
            .as_ref()
            .ok_or_else(|| FfiError::Failed("Network discovery is not available.".to_owned()))?;
        let own = self.identity.fingerprint();
        discovery
            .browse(move |event| match event {
                DiscoveryEvent::Found(device) if device.fingerprint != Some(own) => {
                    listener.on_found(FfiNearbyDevice {
                        instance: device.instance,
                        name: device.name,
                        device_id: device.fingerprint.map(|f| f.device_id().to_string()),
                        platform: device.platform.as_str().to_owned(),
                        addresses: device.addresses.iter().map(ToString::to_string).collect(),
                    });
                }
                DiscoveryEvent::Lost { instance } => listener.on_lost(instance),
                DiscoveryEvent::Found(_) => {}
            })
            .map_err(FfiError::failed)
    }

    pub fn stop_discovery(&self) {
        if let Some(discovery) = &self.discovery {
            discovery.stop_browsing();
        }
    }

    /// Connects to a host. Blocks until the session starts or fails; call it from a
    /// background thread.
    ///
    /// One connection at a time: this first ends the connection being made and the session
    /// being shown. A connection that is replaced, or stopped with [`Self::disconnect`], ends
    /// with [`FfiError::Cancelled`] and reports nothing more to its listener.
    pub fn connect(
        &self,
        address: String,
        method: FfiAuthMethod,
        password: Option<String>,
        remember: bool,
        listener: Arc<dyn ViewerListener>,
    ) -> Result<Arc<RemoteSession>, FfiError> {
        let credentials = match method {
            FfiAuthMethod::Attended => ViewerCredentials::Attended,
            FfiAuthMethod::TrustedDevice => ViewerCredentials::TrustedDevice,
            FfiAuthMethod::Password => ViewerCredentials::Password(Zeroizing::new(
                password
                    .filter(|p| !p.is_empty())
                    .ok_or_else(|| FfiError::Invalid("Enter the password.".to_owned()))?,
            )),
        };
        // Refuse before ending the session being shown.
        ensure_platform_thread()?;
        let attempt = self.viewing.begin();
        let bridge = Arc::new(ViewerBridge::new(listener, attempt.clone()));
        let outputs = ViewerOutputs {
            events: bridge.clone(),
            video: bridge,
        };
        let port = self.settings().port;
        let session = self.block_on(async {
            let address = resolve_address(&address, port)
                .await
                .map_err(FfiError::failed)?;
            let expected_host = self
                .saved_hosts
                .list()
                .into_iter()
                .find(|host| host.address == address.to_string())
                .map(|host| host.fingerprint);
            let request = ConnectRequest {
                address,
                expected_host,
                credentials,
                requested_permissions: PermissionSet::all(),
            };
            let session = self
                .viewer
                .connect(request, outputs, &attempt)
                .await
                .map_err(|error| match error {
                    ConnectError::Cancelled => FfiError::Cancelled,
                    other => FfiError::failed(other),
                })?;
            Ok::<_, FfiError>((session, address))
        })??;
        let (session, address) = session;
        if remember {
            let host = session.host();
            let saved = SavedHost {
                name: host.name.as_str().to_owned(),
                address: address.to_string(),
                fingerprint: host.fingerprint,
                platform: host.platform,
                last_connected_unix: now(),
            };
            if let Err(error) = self.saved_hosts.upsert(saved) {
                tracing::warn!(%error, "could not save host");
            }
        }
        let session = Arc::new(RemoteSession::new(session, self.runtime.handle().clone()));
        self.viewing.keep(&attempt, session)
    }

    /// Ends the connection being made, or the session being shown. The host closes any
    /// question it still shows ("Allow?", "Share screen?"), and the listener hears nothing more.
    pub fn disconnect(&self) {
        self.viewing.stop();
    }

    // ---------- host (Android) ----------

    pub fn start_hosting(
        &self,
        config: FfiHostConfig,
        video: Arc<dyn FrameSourceFactory>,
        input: Arc<dyn InputSink>,
        consent: Arc<dyn ConsentHandler>,
        listener: Arc<dyn HostListener>,
    ) -> Result<(), FfiError> {
        let mut settings = self.settings();
        settings.port = config.port;
        settings.allow_attended = config.allow_attended;
        settings.clipboard_enabled = config.clipboard_enabled;
        settings.file_transfer_enabled = config.file_transfer_enabled;
        settings.hosting_enabled = true;
        self.store_settings(settings.clone())?;

        let mut hosting = self.hosting.lock().map_err(FfiError::failed)?;
        if hosting.is_some() {
            return Ok(());
        }
        let service = HostService::new(
            HostDependencies {
                video: Arc::new(ForeignVideoFactory(video)),
                input: Arc::new(ForeignInput(input)),
                clipboard: self.clipboard.clone(),
                consent: Arc::new(ForeignConsent(consent)),
                trust: self.trust.clone(),
                downloads: self.downloads.clone(),
                audit: self.audit.clone(),
                observer: Arc::new(ForeignHostObserver(listener)),
            },
            settings.host_policy(),
        );
        let listener = self
            .block_on(async { QuicListener::bind(&self.identity, settings.port) })?
            .map_err(FfiError::failed)?;
        let listener = Arc::new(listener);
        let serving = service.clone();
        let serve_listener: Arc<dyn Listener> = listener.clone();
        self.runtime
            .spawn(async move { serving.serve(serve_listener).await });
        if let Some(discovery) = &self.discovery {
            let advertisement = Advertisement {
                fingerprint: self.identity.fingerprint(),
                name: DeviceName::sanitize_or_default(&settings.device_name),
                platform: Platform::current(),
                port: settings.port,
            };
            if let Err(error) = discovery.advertise(&advertisement) {
                tracing::warn!(%error, "could not announce on the LAN");
            }
        }
        *hosting = Some(Hosting { service, listener });
        Ok(())
    }

    pub fn stop_hosting(&self) {
        let stopped = self.hosting.lock().ok().and_then(|mut h| h.take());
        if let Some(hosting) = stopped {
            hosting.service.end_all_sessions();
            hosting.listener.shutdown();
        }
        if let Some(discovery) = &self.discovery {
            discovery.stop_advertising();
        }
    }

    pub fn is_hosting(&self) -> bool {
        self.hosting.lock().map(|h| h.is_some()).unwrap_or(false)
    }

    pub fn host_sessions(&self) -> Vec<FfiHostSession> {
        let Ok(service) = self.host_service() else {
            return Vec::new();
        };
        service
            .sessions()
            .iter()
            .map(|info| FfiHostSession {
                session_id: info.session_id.to_string(),
                viewer: FfiPeer::from(&info.viewer),
                permissions: info.permissions.into(),
                address: info.address.clone(),
            })
            .collect()
    }

    pub fn end_host_session(&self, session_id: String) -> Result<(), FfiError> {
        let id = uuid::Uuid::parse_str(&session_id)
            .map(SessionId::from_uuid)
            .map_err(|_| FfiError::Invalid("Unknown session.".to_owned()))?;
        self.host_service()?.end_session(&id);
        Ok(())
    }

    pub fn end_all_host_sessions(&self) {
        if let Ok(service) = self.host_service() {
            service.end_all_sessions();
        }
    }

    pub fn set_host_session_permissions(
        &self,
        session_id: String,
        permissions: FfiPermissions,
    ) -> Result<(), FfiError> {
        let id = uuid::Uuid::parse_str(&session_id)
            .map(SessionId::from_uuid)
            .map_err(|_| FfiError::Invalid("Unknown session.".to_owned()))?;
        self.host_service()?
            .set_session_permissions(&id, permissions.into());
        Ok(())
    }

    pub fn has_unattended_password(&self) -> bool {
        self.settings().unattended_password.is_some()
    }

    /// Hashes and stores the unattended password. Slow on purpose (Argon2id).
    pub fn set_unattended_password(&self, password: String) -> Result<(), FfiError> {
        let password = Zeroizing::new(password);
        validate_access_password(&password).map_err(|e| FfiError::Invalid(e.to_string()))?;
        let verifier = PasswordVerifier::create(&password).map_err(FfiError::failed)?;
        let mut settings = self.settings();
        settings.unattended_password = Some(verifier);
        self.store_settings(settings)
    }

    pub fn clear_unattended_password(&self) -> Result<(), FfiError> {
        let mut settings = self.settings();
        settings.unattended_password = None;
        self.store_settings(settings)
    }

    pub fn trusted_devices(&self) -> Vec<FfiTrustedDevice> {
        use cdrp_application::ports::TrustStore;
        self.trust
            .list()
            .iter()
            .map(|trusted| FfiTrustedDevice {
                device: FfiPeer::from(&trusted.device),
                permissions: trusted.permissions.into(),
                added_at_unix: trusted.added_at_unix,
                last_seen_unix: trusted.last_seen_unix,
            })
            .collect()
    }

    /// The saved sharing choices; `start_hosting` should be called with these.
    pub fn host_config(&self) -> FfiHostConfig {
        let settings = self.settings();
        FfiHostConfig {
            port: settings.port,
            allow_attended: settings.allow_attended,
            clipboard_enabled: settings.clipboard_enabled,
            file_transfer_enabled: settings.file_transfer_enabled,
        }
    }

    /// Saves sharing choices. Running sessions lose what is switched off at once;
    /// a new port is used the next time sharing starts.
    pub fn save_host_config(&self, config: FfiHostConfig) -> Result<(), FfiError> {
        let mut settings = self.settings();
        settings.port = config.port;
        settings.allow_attended = config.allow_attended;
        settings.clipboard_enabled = config.clipboard_enabled;
        settings.file_transfer_enabled = config.file_transfer_enabled;
        self.store_settings(settings)
    }

    /// Newest first: who connected, failed sign-ins, trust changes.
    pub fn audit_log(&self, limit: u32) -> Vec<FfiAuditRecord> {
        let limit = usize::try_from(limit)
            .unwrap_or(usize::MAX)
            .min(MAX_AUDIT_RECORDS);
        self.audit
            .recent(limit)
            .into_iter()
            .map(|record| FfiAuditRecord {
                unix_time: record.unix_time,
                title: record.title().to_owned(),
                device_id: record.device,
                detail: record.detail,
            })
            .collect()
    }

    pub fn revoke_device(&self, fingerprint: String) -> Result<(), FfiError> {
        use cdrp_application::ports::TrustStore;
        let fingerprint = fingerprint
            .parse()
            .map_err(|_| FfiError::Invalid("Unknown device.".to_owned()))?;
        match self.host_service() {
            Ok(service) => service.revoke_device(&fingerprint).map(|_| ()),
            Err(_) => self.trust.remove(&fingerprint).map(|_| ()),
        }
        .map_err(FfiError::failed)
    }
}

impl Drop for CrossDeskCore {
    fn drop(&mut self) {
        self.stop_hosting();
    }
}
