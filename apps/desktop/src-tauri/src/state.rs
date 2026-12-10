//! Composition root: builds every adapter once and wires them into the use cases.

use std::collections::HashMap;
use std::path::PathBuf;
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
use crate::windows::SessionWindows;

/// A running listener for incoming viewers.
struct Hosting {
    listener: Arc<QuicListener>,
}

pub struct AppState {
    paths: AppPaths,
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
    pub session_windows: SessionWindows,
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

/// Where the installer puts Cisco's H.264 library (see the NSIS, MSI and deb scripts).
pub fn installed_codec_folder() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("codecs"))
    } else {
        Some(PathBuf::from("/var/lib/crossdesk/codecs"))
    }
}

/// Makes sure Cisco's H.264 library is there, in the background, if the installer could not.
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

        let codec = CodecLibrary::cisco(
            &paths.data_dir.join("codecs"),
            installed_codec_folder().as_deref(),
        );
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
            paths,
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
            session_windows: SessionWindows::default(),
            saved_hosts,
            audit,
            consent,
            downloads,
            discovery,
            nearby: Arc::new(Mutex::new(HashMap::new())),
        };
        state.start_browsing(app.clone());
        // Settings or trusted devices may have changed while the service was unreachable.
        state.refresh_sign_in_access();
        Ok(state)
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Saves settings and applies them to running services.
    pub fn store_settings(&self, settings: AppSettings) -> CommandResult<()> {
        let was_on = self.settings().sign_in_access;
        self.save_and_apply(settings.clone())?;
        let Err(error) = self.sync_sign_in_access(was_on) else {
            return Ok(());
        };
        if settings.sign_in_access == was_on {
            tracing::warn!(%error, "the sign-in screen still uses the earlier settings");
            return Ok(());
        }
        // The switch itself could not be changed: show the real state again.
        self.save_and_apply(AppSettings {
            sign_in_access: was_on,
            ..settings
        })?;
        Err(CommandError::Failed(format!(
            "Could not change connecting before sign-in: {error}"
        )))
    }

    fn save_and_apply(&self, settings: AppSettings) -> CommandResult<()> {
        self.settings_store
            .save(&settings)
            .map_err(CommandError::failed)?;
        self.host.update_policy(settings.host_policy());
        if let Ok(mut current) = self.settings.lock() {
            *current = settings;
        }
        Ok(())
    }

    /// Windows: gives the service fresh copies of the settings, device key and trusted
    /// devices for the sign-in screen host, or switches it off (ADR-013).
    #[cfg(target_os = "windows")]
    fn sync_sign_in_access(&self, was_on: bool) -> Result<(), String> {
        let files = if self.settings().sign_in_access {
            Some(cdrp_platform::SignInFiles {
                settings: std::fs::read(self.paths.settings_file()).map_err(failed)?,
                device_key: std::fs::read(self.paths.device_key_file()).map_err(failed)?,
                // There is no file until the first device is trusted.
                trusted_devices: std::fs::read(self.paths.trusted_devices_file())
                    .unwrap_or_default(),
            })
        } else if was_on {
            None
        } else {
            return Ok(());
        };
        cdrp_platform::save_sign_in_access(files)
    }

    #[cfg(not(target_os = "windows"))]
    fn sync_sign_in_access(&self, _was_on: bool) -> Result<(), String> {
        let _ = &self.paths;
        Ok(())
    }

    /// Call after the trusted devices changed, so a removed device is also locked out at
    /// the sign-in screen.
    pub fn refresh_sign_in_access(&self) {
        if let Err(error) = self.sync_sign_in_access(false) {
            tracing::warn!(%error, "could not update the sign-in screen host");
        }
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

    /// Ends an outgoing session. Returns `false` if it was already over.
    pub fn disconnect_viewer(&self, session_id: &str) -> bool {
        let session = self
            .viewer_sessions
            .lock()
            .ok()
            .and_then(|mut sessions| sessions.remove(session_id));
        session.map(|session| session.disconnect()).is_some()
    }

    /// Turns a device ID of a known device into its address. Anything else is returned as is.
    pub fn resolve_target(&self, target: &str) -> String {
        let wanted = normalize_device_id(target);
        let nearby = self.nearby.lock().ok().and_then(|devices| {
            devices
                .values()
                .filter(|device| {
                    device
                        .fingerprint
                        .is_some_and(|f| normalize_device_id(&f.device_id().to_string()) == wanted)
                })
                .flat_map(|device| device.addresses.iter())
                .min_by_key(|address| address.is_ipv6())
                .map(ToString::to_string)
        });
        let saved = || {
            self.saved_hosts
                .list()
                .into_iter()
                .find(|host| {
                    normalize_device_id(&host.fingerprint.device_id().to_string()) == wanted
                })
                .map(|host| host.address)
        };
        nearby.or_else(saved).unwrap_or_else(|| target.to_owned())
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

/// "k7qm 2xad-4ftr" and "K7QM-2XAD-4FTR" are the same device ID.
fn normalize_device_id(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_ids_compare_without_spaces_dashes_or_case() {
        assert_eq!(normalize_device_id("k7qm 2xad-4ftr"), "K7QM2XAD4FTR");
        assert_eq!(
            normalize_device_id("K7QM-2XAD-4FTR"),
            normalize_device_id("k7qm2xad4ftr")
        );
    }
}
