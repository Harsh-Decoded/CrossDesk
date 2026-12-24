//! What the desktop and phone apps have in common, above the use cases and below the screens.
//!
//! An app creates one [`App`], hands in what only its system can do, calls it when the person does
//! something, and draws the [`Overview`] it gives back. All rules live here or below, so that the
//! same thing works in the same way on every system.

mod connecting;
mod downloads;
mod error;
mod files;
mod keys;
mod known_devices;
mod overview;
mod phone;
mod settings;
mod sharing;
mod sign_in;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use cdrp_application::ports::{
    ClipboardPort, CopiedFilesPorts, DownloadStore, FileClipboardPort, SoundPlayer, TrustStore,
};
use cdrp_application::sound::SoundPartners;
use cdrp_application::viewer::{ViewerDependencies, ViewerService, ViewerSound};
use cdrp_discovery::LanDiscovery;
use cdrp_domain::{DeviceFingerprint, DeviceName, TrustedDevice};
use cdrp_presentation::{FileRow, Presenter};
use cdrp_security::DeviceIdentity;
use cdrp_storage::{
    AppPaths, AppSettings, JsonTrustStore, JsonlAuditLog, LocalFiles, SavedHostStore,
    SettingsStore, load_or_create_identity,
};
use cdrp_transport::QuicDialer;
use tokio::runtime::Handle;

pub use cdrp_application::CancellationToken;
pub use connecting::{ConnectFailure, Connected, SessionNews, SessionScreen};
pub use error::{AppError, AppResult};
pub use files::{send_file, stop_file};
pub use keys::press_keys;
pub use overview::{AccessState, Overview, SettingsState, ThisDevice};
pub use phone::{ChosenContents, ChosenFile, SessionFiles};
pub use settings::{Change, NewPassword};
pub use sharing::{Answer, HostPorts, HostScreen};
pub use sign_in::SignInService;

use downloads::Downloads;
use files::Files;
use known_devices::Nearby;
use settings::KeptSettings;
use sharing::{Door, Host};

/// What an app is told while it runs.
pub trait AppListener: Send + Sync {
    /// The [`Overview`] on the screen is out of date.
    fn changed(&self);
    /// A file moved on. This happens often, so it does not count as a change of the state.
    fn file(&self, row: &FileRow);
}

/// Where somebody copies and pastes files on this device.
pub enum FileClipboard {
    /// Not at all.
    None,
    /// On the clipboard of the system.
    System(Arc<dyn FileClipboardPort>),
    /// With the buttons of [`SessionFiles`], and only while this device controls another one.
    Phone,
}

impl std::fmt::Debug for FileClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::System(_) => "System",
            Self::Phone => "Phone",
        })
    }
}

/// What an app hands in when it starts.
pub struct AppConfig {
    pub paths: AppPaths,
    pub presenter: Arc<Presenter>,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    pub file_clipboard: FileClipboard,
    /// Where received files go, if that is not a folder: Android has an own place for downloads.
    pub downloads: Option<Arc<dyn DownloadStore>>,
    /// Lets the person here hear other devices.
    pub sound_player: Option<Arc<dyn SoundPlayer>>,
    /// The name of this device where the system decides it, as on a phone. It wins every time.
    pub device_name: Option<String>,
    /// Windows: the service that lets people in before anyone signs in.
    pub sign_in_service: Option<Arc<dyn SignInService>>,
    pub listener: Arc<dyn AppListener>,
    /// The runtime that connections and transfers run on.
    pub runtime: Handle,
}

impl std::fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppConfig")
            .field("paths", &self.paths)
            .finish_non_exhaustive()
    }
}

pub struct App {
    paths: AppPaths,
    presenter: Arc<Presenter>,
    listener: Arc<dyn AppListener>,
    runtime: Handle,
    settings: Arc<KeptSettings>,
    sign_in_service: Option<Arc<dyn SignInService>>,
    identity: DeviceIdentity,
    clipboard: Option<Arc<dyn ClipboardPort>>,
    copied_files: Option<CopiedFilesPorts>,
    /// Whom this device hears, and who hears it.
    sound_partners: Arc<SoundPartners>,
    downloads: Arc<Downloads>,
    /// Where received files go: `downloads`, or what the app has handed in.
    received: Arc<dyn DownloadStore>,
    /// See [`FileClipboard::Phone`].
    is_phone: bool,
    saved: SavedHostStore,
    trust: Arc<JsonTrustStore>,
    audit: Arc<JsonlAuditLog>,
    viewer: ViewerService,
    discovery: Option<LanDiscovery>,
    nearby: Arc<Nearby>,
    files: Arc<Files>,
    host: Mutex<Option<Host>>,
    door: Mutex<Door>,
    /// Held while the rights of a person are read and changed.
    allowing: Mutex<()>,
    /// See [`Self::set_can_be_controlled`].
    can_be_controlled: Arc<AtomicBool>,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("device", &self.identity.fingerprint())
            .finish_non_exhaustive()
    }
}

impl App {
    /// Reads, or creates, everything this device keeps.
    pub fn open(config: AppConfig) -> AppResult<Self> {
        let AppConfig {
            paths,
            presenter,
            clipboard,
            file_clipboard,
            sound_player,
            downloads: own_downloads,
            device_name,
            sign_in_service,
            listener,
            runtime,
        } = config;
        let cannot = |error: &dyn std::fmt::Display| AppError::failed("could not start", error);

        let settings_store = SettingsStore::new(paths.settings_file());
        let mut settings = settings_store.load().map_err(|e| cannot(&e))?;
        if let Some(name) = device_name.and_then(|name| DeviceName::new(&name).ok()) {
            settings.device_name = name.to_string();
        }
        let identity = load_or_create_identity(&paths.data_dir).map_err(|e| cannot(&e))?;
        let trust = JsonTrustStore::open(paths.trusted_devices_file()).map_err(|e| cannot(&e))?;
        let saved = SavedHostStore::open(paths.saved_hosts_file()).map_err(|e| cannot(&e))?;
        let downloads = Arc::new(Downloads::new(
            settings
                .download_folder
                .clone()
                .unwrap_or_else(|| paths.default_downloads.clone()),
        ));
        let received = own_downloads.unwrap_or_else(|| downloads.clone());
        let dialer = {
            // quinn needs the runtime when an endpoint is created.
            let _inside = runtime.enter();
            QuicDialer::new(&identity).map_err(|e| cannot(&e))?
        };
        let sound_partners = SoundPartners::new(identity.fingerprint());
        let is_phone = matches!(file_clipboard, FileClipboard::Phone);
        let copied_files = match file_clipboard {
            FileClipboard::System(clipboard) => Some(CopiedFilesPorts {
                clipboard,
                local: Arc::new(LocalFiles),
            }),
            FileClipboard::None | FileClipboard::Phone => None,
        };
        let viewer = ViewerService::new(ViewerDependencies {
            dialer: Arc::new(dialer),
            device_name: DeviceName::sanitize_or_default(&settings.device_name),
            clipboard: clipboard.clone(),
            copied_files: copied_files.clone(),
            sound: sound_player.map(|player| ViewerSound {
                player,
                partners: Arc::clone(&sound_partners),
            }),
            downloads: Arc::clone(&received),
        });
        let discovery = LanDiscovery::new()
            .inspect_err(|error| tracing::warn!(%error, "devices on the network cannot be found"))
            .ok();
        let app = Self {
            audit: Arc::new(JsonlAuditLog::new(paths.audit_log_file())),
            nearby: Arc::new(Nearby::new(identity.fingerprint())),
            trust: Arc::new(trust),
            settings: Arc::new(KeptSettings::new(settings_store, settings)),
            sign_in_service,
            host: Mutex::new(None),
            door: Mutex::default(),
            allowing: Mutex::default(),
            can_be_controlled: Arc::new(AtomicBool::new(true)),
            files: Arc::new(Files::new(Arc::clone(&presenter), Arc::clone(&listener))),
            paths,
            presenter,
            listener,
            runtime,
            identity,
            clipboard,
            copied_files,
            sound_partners,
            downloads,
            received,
            is_phone,
            saved,
            viewer,
            discovery,
        };
        // Something may have changed while the service did not answer.
        app.refresh_sign_in_service();
        Ok(app)
    }

    pub fn presenter(&self) -> &Presenter {
        &self.presenter
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn fingerprint(&self) -> DeviceFingerprint {
        self.identity.fingerprint()
    }

    pub fn device_id(&self) -> String {
        self.fingerprint().device_id().to_string()
    }

    pub fn clipboard(&self) -> Option<&Arc<dyn ClipboardPort>> {
        self.clipboard.as_ref()
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.now()
    }

    pub(crate) fn trusted_devices(&self) -> Vec<TrustedDevice> {
        self.trust.list()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.close_door();
        self.wait_until_everybody_left();
    }
}
