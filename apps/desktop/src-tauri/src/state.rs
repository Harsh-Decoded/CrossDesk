//! Composition root: builds every adapter once and wires them into the use cases.

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};

use cdrp_application::host::{HostDependencies, HostService};
use cdrp_application::ports::Listener;
use cdrp_application::viewer::{ViewerDependencies, ViewerService};
use cdrp_discovery::{Advertisement, DiscoveredDevice, DiscoveryEvent, LanDiscovery};
use cdrp_domain::{DeviceFingerprint, DeviceName, Platform};
use cdrp_platform::{CodecLibrary, PlatformConfig};
use cdrp_security::DeviceIdentity;
use cdrp_storage::{
    AppPaths, AppSettings, JsonTrustStore, JsonlAuditLog, SavedHostStore, SettingsStore,
    load_or_create_identity,
};
use cdrp_transport::{QuicDialer, QuicListener};
use tauri::AppHandle;

use crate::bridge::{
    ChangeableDownloads, UiConsentPrompt, UiHostObserver, ViewerSessions, emit_nearby,
};
use crate::dto::NearbyDto;
use crate::error::{CommandError, CommandResult};

/// A running listener for incoming viewers.
struct Hosting {
    listener: Arc<QuicListener>,
}

pub struct AppState {
    pub settings_store: SettingsStore,
    pub settings: Mutex<AppSettings>,
    pub fingerprint: DeviceFingerprint,
    identity: DeviceIdentity,
    pub host: HostService,
    pub host_warning: Option<String>,
    pub codec: CodecLibrary,
    hosting: Mutex<Option<Hosting>>,
    pub viewer: ViewerService,
    pub viewer_sessions: ViewerSessions,
    pub saved_hosts: SavedHostStore,
    pub audit: Arc<JsonlAuditLog>,
    pub consent: Arc<UiConsentPrompt>,
    pub downloads: Arc<ChangeableDownloads>,
    discovery: Option<LanDiscovery>,
    pub nearby: Arc<Mutex<HashMap<String, DiscoveredDevice>>>,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("device", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

/// Fetches Cisco's H.264 library in the background so the first session starts quickly.
fn prepare_codec(codec: CodecLibrary) {
    std::thread::spawn(move || {
        if let Err(error) = codec.ensure_ready() {
            tracing::warn!(%error, "video codec not ready yet; will retry when sharing starts");
        }
    });
}

fn failed(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl AppState {
    pub fn initialize(app: &AppHandle, test_pattern: bool) -> Result<Self, String> {
        let paths = AppPaths::for_current_user().ok_or("cannot find the user's data folder")?;
        let settings_store = SettingsStore::new(paths.settings_file());
        let settings = settings_store.load().map_err(failed)?;
        let identity = load_or_create_identity(&paths.data_dir).map_err(failed)?;
        let trust = Arc::new(JsonTrustStore::open(paths.trusted_devices_file()).map_err(failed)?);
        let audit = Arc::new(JsonlAuditLog::new(paths.audit_log_file()));
        let saved_hosts = SavedHostStore::open(paths.saved_hosts_file()).map_err(failed)?;
        let download_folder = settings
            .download_folder
            .clone()
            .unwrap_or_else(|| paths.default_downloads.clone());
        let downloads = Arc::new(ChangeableDownloads::new(download_folder));
        let consent = Arc::new(UiConsentPrompt::new(app.clone()));

        let codec = CodecLibrary::cisco(&paths.data_dir.join("codecs"));
        prepare_codec(codec.clone());
        let platform = cdrp_platform::host_adapters(&PlatformConfig {
            data_dir: paths.data_dir.clone(),
            test_pattern,
            codec: codec.clone(),
        });
        let host_warning = platform.warning.clone();
        let host = HostService::new(
            HostDependencies {
                video: platform.video,
                input: platform.input,
                clipboard: platform.clipboard.clone(),
                consent: consent.clone(),
                trust,
                downloads: downloads.clone(),
                audit: audit.clone(),
                observer: Arc::new(UiHostObserver { app: app.clone() }),
            },
            settings.host_policy(),
        );

        // quinn needs a Tokio runtime when an endpoint is created.
        let dialer =
            tauri::async_runtime::block_on(async { QuicDialer::new(&identity) }).map_err(failed)?;
        let viewer = ViewerService::new(ViewerDependencies {
            dialer: Arc::new(dialer),
            device_name: DeviceName::sanitize_or_default(&settings.device_name),
            clipboard: platform.clipboard,
            downloads: downloads.clone(),
        });

        let discovery = LanDiscovery::new()
            .inspect_err(|error| tracing::warn!(%error, "LAN discovery unavailable"))
            .ok();
        let state = Self {
            settings_store,
            settings: Mutex::new(settings),
            fingerprint: identity.fingerprint(),
            identity,
            host,
            host_warning,
            codec,
            hosting: Mutex::new(None),
            viewer,
            viewer_sessions: Arc::new(Mutex::new(HashMap::new())),
            saved_hosts,
            audit,
            consent,
            downloads,
            discovery,
            nearby: Arc::new(Mutex::new(HashMap::new())),
        };
        state.start_browsing(app.clone());
        Ok(state)
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Saves settings and applies them to running services.
    pub fn store_settings(&self, settings: AppSettings) -> CommandResult<()> {
        self.settings_store
            .save(&settings)
            .map_err(CommandError::failed)?;
        self.host.update_policy(settings.host_policy());
        if let Ok(mut current) = self.settings.lock() {
            *current = settings;
        }
        Ok(())
    }

    pub fn is_hosting(&self) -> bool {
        self.hosting.lock().map(|h| h.is_some()).unwrap_or(false)
    }

    /// Starts accepting viewers and announces this device on the LAN.
    pub fn start_hosting(&self) -> CommandResult<()> {
        let mut hosting = self.hosting.lock().map_err(CommandError::failed)?;
        if hosting.is_some() {
            return Ok(());
        }
        let settings = self.settings();
        let listener = tauri::async_runtime::block_on(async {
            QuicListener::bind(&self.identity, settings.port)
        })
        .map_err(|error| {
            CommandError::Failed(format!("Cannot listen on port {}: {error}", settings.port))
        })?;
        let listener = Arc::new(listener);
        let host = self.host.clone();
        let serve_listener: Arc<dyn Listener> = listener.clone();
        tauri::async_runtime::spawn(async move { host.serve(serve_listener).await });

        if let Some(discovery) = &self.discovery {
            let advertisement = Advertisement {
                fingerprint: self.fingerprint,
                name: DeviceName::sanitize_or_default(&settings.device_name),
                platform: Platform::current(),
                port: settings.port,
            };
            if let Err(error) = discovery.advertise(&advertisement) {
                tracing::warn!(%error, "could not announce on the LAN");
            }
        }
        *hosting = Some(Hosting { listener });
        Ok(())
    }

    pub fn stop_hosting(&self) {
        let stopped = self.hosting.lock().ok().and_then(|mut h| h.take());
        if let Some(hosting) = stopped {
            hosting.listener.shutdown();
        }
        self.host.end_all_sessions();
        if let Some(discovery) = &self.discovery {
            discovery.stop_advertising();
        }
    }

    fn start_browsing(&self, app: AppHandle) {
        let Some(discovery) = &self.discovery else {
            return;
        };
        let nearby = Arc::clone(&self.nearby);
        let own = self.fingerprint;
        let result = discovery.browse(move |event| {
            let Ok(mut devices) = nearby.lock() else {
                return;
            };
            match event {
                DiscoveryEvent::Found(device) if device.fingerprint != Some(own) => {
                    devices.insert(device.instance.clone(), device);
                }
                DiscoveryEvent::Lost { instance } => {
                    devices.remove(&instance);
                }
                DiscoveryEvent::Found(_) => return,
            }
            emit_nearby(&app, devices.values().map(NearbyDto::from).collect());
        });
        if let Err(error) = result {
            tracing::warn!(%error, "LAN browsing unavailable");
        }
    }
}

/// The LAN address other devices can use to reach this one (best guess).
pub fn primary_address() -> Option<String> {
    // Connecting a UDP socket sends nothing; it only asks the OS which interface it would use.
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let address: SocketAddr = socket.local_addr().ok()?;
    (!address.ip().is_unspecified()).then(|| address.ip().to_string())
}
