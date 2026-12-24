//! The sign-in screen host: accepts viewers while nobody is signed in to Windows.
//!
//! Composition root for that one job. It runs as SYSTEM, started and stopped by the
//! service, and uses copies of the app's settings, device key and trusted devices, so it
//! is the same device to viewers and lets the same people in. See ADR-013.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::CancellationToken;
use cdrp_application::host::{HostDependencies, HostService};
use cdrp_application::ports::{
    ConsentDecision, ConsentPrompt, ConsentRequest, DownloadStore, HostEvent, HostObserver,
    IncomingFile, NewFolder, StorageError,
};
use cdrp_discovery::{Advertisement, LanDiscovery};
use cdrp_domain::transfer::SafeFileName;
use cdrp_domain::{DeviceName, Platform};
use cdrp_platform::CodecLibrary;
use cdrp_security::DeviceIdentity;
use cdrp_storage::{
    AppSettings, JsonTrustStore, JsonlAuditLog, SettingsStore, identity_from_bytes,
};
use cdrp_transport::QuicListener;

use crate::policy::sign_in_policy;
use crate::store::MachineStore;

const CHECK_INTERVAL: Duration = Duration::from_secs(1);
/// The app of the person who just signed out may still be closing and holding the port.
const BIND_ATTEMPTS: u32 = 10;
/// The host itself stops waiting for its viewers after little more than a second.
const LONGEST_GOODBYE: Duration = Duration::from_secs(2);

/// Nobody is at the sign-in screen to answer a request.
struct NobodyToAsk;

#[async_trait]
impl ConsentPrompt for NobodyToAsk {
    async fn ask(&self, _request: ConsentRequest) -> ConsentDecision {
        ConsentDecision::Deny
    }

    fn dismiss(&self, _id: &str) {}
}

/// There is no window to show events in; sessions are written to the activity log.
struct NoWindow;

impl HostObserver for NoWindow {
    fn on_host_event(&self, _event: HostEvent) {}
}

/// File transfer is switched off at the sign-in screen: there is no user to receive files.
struct NoDownloads;

#[async_trait]
impl DownloadStore for NoDownloads {
    async fn begin(&self, _name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        Err(nobody_here())
    }
    async fn new_folder(&self, _name: &SafeFileName) -> Result<NewFolder, StorageError> {
        Err(nobody_here())
    }
}

fn nobody_here() -> StorageError {
    StorageError::Io("files cannot be received at the sign-in screen".to_owned())
}

fn failed(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Where the installer put Cisco's H.264 library: next to this program.
fn installed_codec_folder() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("codecs"))
}

fn build_host(store: &MachineStore, settings: &AppSettings) -> Result<HostService, String> {
    let paths = store.paths();
    let codec = CodecLibrary::cisco(
        &paths.data_dir.join("codecs"),
        installed_codec_folder().as_deref(),
    );
    let adapters = cdrp_platform::sign_in_host_adapters(codec);
    let trust = JsonTrustStore::open(paths.trusted_devices_file()).map_err(failed)?;
    Ok(HostService::new(
        HostDependencies {
            video: adapters.video,
            input: adapters.input,
            clipboard: adapters.clipboard,
            // Nobody is signed in who could have copied files.
            copied_files: None,
            // Nobody is signed in, so nothing plays that somebody wants to hear.
            sound: None,
            consent: Arc::new(NobodyToAsk),
            trust: Arc::new(trust),
            downloads: Arc::new(NoDownloads),
            audit: Arc::new(JsonlAuditLog::new(paths.audit_log_file())),
            observer: Arc::new(NoWindow),
        },
        sign_in_policy(settings),
    ))
}

async fn bind(identity: &DeviceIdentity, port: u16) -> Result<QuicListener, String> {
    let mut attempt = 1;
    loop {
        match QuicListener::bind(identity, port) {
            Ok(listener) => return Ok(listener),
            Err(error) if attempt >= BIND_ATTEMPTS => {
                return Err(format!("cannot listen on port {port}: {error}"));
            }
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
        }
    }
}

fn announce(identity: &DeviceIdentity, settings: &AppSettings) -> Option<LanDiscovery> {
    let discovery = LanDiscovery::new()
        .inspect_err(|error| tracing::warn!(%error, "LAN discovery unavailable"))
        .ok()?;
    let advertisement = Advertisement {
        fingerprint: identity.fingerprint(),
        name: DeviceName::sanitize_or_default(&settings.device_name),
        platform: Platform::current(),
        port: settings.port,
    };
    if let Err(error) = discovery.advertise(&advertisement) {
        tracing::warn!(%error, "could not announce on the LAN");
    }
    Some(discovery)
}

async fn serve_until_sign_in(store: &MachineStore) -> Result<(), String> {
    let paths = store.paths();
    let settings = SettingsStore::new(paths.settings_file())
        .load()
        .map_err(failed)?;
    if !settings.sign_in_access || !settings.hosting_enabled {
        return Err("connecting before sign-in is switched off".to_owned());
    }
    let key = std::fs::read(paths.device_key_file()).map_err(failed)?;
    let identity = identity_from_bytes(&key).map_err(failed)?;
    let host = build_host(store, &settings)?;

    let listener = Arc::new(bind(&identity, settings.port).await?);
    let closing = CancellationToken::new();
    let close = closing.clone();
    let serving = tokio::spawn(async move { host.serve_until(listener, close).await });
    let discovery = announce(&identity, &settings);
    tracing::info!(
        port = settings.port,
        "accepting viewers at the sign-in screen"
    );

    // From here on the signed-in person's own app is the host.
    while !cdrp_platform::user_signed_in() {
        tokio::time::sleep(CHECK_INTERVAL).await;
    }
    tracing::info!("someone signed in; handing over to their app");
    if let Some(discovery) = &discovery {
        discovery.stop_advertising();
    }
    // Nobody gets in from now on, and everybody who is there is told that it is over.
    closing.cancel();
    if tokio::time::timeout(LONGEST_GOODBYE, serving)
        .await
        .is_err()
    {
        tracing::warn!("some viewers may not know that the session is over");
    }
    Ok(())
}

pub fn run(store: &MachineStore) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "cannot start the sign-in screen host");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(serve_until_sign_in(store)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "the sign-in screen host stopped");
            ExitCode::FAILURE
        }
    }
}
