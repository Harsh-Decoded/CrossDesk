//! Fakes and helpers for end-to-end session tests over real QUIC on localhost.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod clipboard;
pub mod pipes;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use self::clipboard::MemoryClipboard;
use async_trait::async_trait;
use cdrp_application::CancellationToken;
use cdrp_application::host::{HostDependencies, HostPolicy, HostService};
use cdrp_application::ports::*;
use cdrp_application::viewer::{
    ConnectError, ConnectRequest, ViewerCredentials, ViewerDependencies, ViewerOutputs,
    ViewerService, ViewerSession,
};
use cdrp_domain::{
    CloseReason, DeviceFingerprint, DeviceInfo, DeviceName, EncodedFrame, InputEvent, MonitorInfo,
    PermissionSet, Platform, TrustedDevice, VideoSettings,
};
use cdrp_security::{DeviceIdentity, PasswordVerifier};
use cdrp_storage::FolderDownloadStore;
use cdrp_transport::{QuicDialer, QuicListener};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

pub const PASSWORD: &str = "correct horse battery";
pub const WAIT: Duration = Duration::from_secs(10);

// ---------- fakes ----------

/// Streams tiny fake frames, or fails to start like a broken screen capture.
#[derive(Default)]
pub struct FakeVideo {
    pub broken_capture: bool,
    /// Opening waits, like a Wayland host whose user is asked which screen to share, until
    /// [`OpeningWatch::chosen`] is set or the host gives up on it.
    pub ask_which_screen: bool,
    /// The person at the host says no to sharing the screen.
    pub refuse_sharing: bool,
    /// The screen cannot be captured at all.
    pub no_screen: bool,
    pub opening: Arc<OpeningWatch>,
    /// The mouse pointer can be left out of the pictures.
    pub pointers: Option<Arc<Pointers>>,
}

/// Whether the pointer is in the pictures, for each viewer in the order in which they came.
#[derive(Default)]
pub struct Pointers {
    shown: Mutex<Vec<bool>>,
    /// How often a viewer changed something.
    pub changes: AtomicUsize,
    /// From now on they cannot be hidden or shown.
    pub stuck: AtomicBool,
}

impl Pointers {
    pub fn shown(&self) -> Vec<bool> {
        self.shown.lock().unwrap().clone()
    }

    fn add_viewer(&self) -> usize {
        let mut shown = self.shown.lock().unwrap();
        shown.push(true);
        shown.len() - 1
    }
}

/// What happened while a [`FakeVideo`] was opening.
#[derive(Default)]
pub struct OpeningWatch {
    /// How many viewers a screen was asked for.
    pub asked: AtomicUsize,
    pub chosen: AtomicBool,
    pub cancelled: AtomicBool,
}

struct FakeSource {
    keyframe: bool,
    counter: u64,
    broken_capture: bool,
    /// With the number of the viewer.
    pointers: Option<(Arc<Pointers>, usize)>,
}

impl VideoSource for FakeSource {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(vec![MonitorInfo {
            x: 0,
            y: 0,
            id: 7,
            name: "Main".into(),
            width: 1920,
            height: 1080,
            primary: true,
        }])
    }
    fn start(&mut self, _monitor_id: u32, _settings: VideoSettings) -> Result<(), MediaError> {
        if self.broken_capture {
            return Err(MediaError::CaptureUnavailable("broken".into()));
        }
        self.keyframe = true;
        Ok(())
    }
    fn next_frame(&mut self) -> Result<Option<EncodedFrame>, MediaError> {
        std::thread::sleep(Duration::from_millis(20));
        self.counter += 1;
        let keyframe = std::mem::take(&mut self.keyframe);
        Ok(Some(EncodedFrame {
            data: vec![0, 0, 0, 1, 0x65, self.counter as u8],
            keyframe,
            width: 1920,
            height: 1080,
            timestamp_us: self.counter * 20_000,
        }))
    }
    fn request_keyframe(&mut self) {
        self.keyframe = true;
    }
    fn update_settings(&mut self, _settings: VideoSettings) -> Result<(), MediaError> {
        Ok(())
    }
    fn stop(&mut self) {}
    fn can_hide_pointer(&self) -> bool {
        self.pointers.is_some()
    }
    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        if let Some((pointers, viewer)) = &self.pointers {
            if pointers.stuck.load(Ordering::SeqCst) {
                return Err(MediaError::CaptureUnavailable("refused".to_owned()));
            }
            *pointers.shown.lock().unwrap().get_mut(*viewer).unwrap() = shown;
            pointers.changes.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

impl VideoSourceFactory for FakeVideo {
    fn create(&self, cancel: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        if self.refuse_sharing {
            return Err(MediaError::PermissionDenied);
        }
        if self.no_screen {
            return Err(MediaError::CaptureUnavailable("no display".to_owned()));
        }
        if self.ask_which_screen {
            self.opening.asked.fetch_add(1, Ordering::SeqCst);
            let started = std::time::Instant::now();
            while !self.opening.chosen.load(Ordering::SeqCst) {
                if cancel.is_cancelled() {
                    self.opening.cancelled.store(true, Ordering::SeqCst);
                    return Err(MediaError::Cancelled);
                }
                if started.elapsed() > WAIT {
                    return Err(MediaError::PermissionDenied);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        Ok(Box::new(FakeSource {
            keyframe: true,
            counter: 0,
            broken_capture: self.broken_capture,
            pointers: self
                .pointers
                .clone()
                .map(|pointers| (Arc::clone(&pointers), pointers.add_viewer())),
        }))
    }
}

#[derive(Default)]
pub struct RecordingInjector {
    pub events: Mutex<Vec<InputEvent>>,
}

impl InputInjector for RecordingInjector {
    fn inject(&self, event: &InputEvent, _monitor: &MonitorInfo) -> Result<(), SystemError> {
        self.events.lock().unwrap().push(event.clone());
        Ok(())
    }
}

pub struct ScriptedConsent {
    pub decision: Mutex<ConsentDecision>,
    pub codes: Mutex<Vec<String>>,
    /// IDs of the requests asked, and of those the host took off the screen again.
    pub asked: Mutex<Vec<String>>,
    pub dismissed: Mutex<Vec<String>>,
    /// How long the pretend person takes to answer.
    pub delay: Mutex<Duration>,
}

impl ScriptedConsent {
    pub fn new(decision: ConsentDecision) -> Self {
        Self {
            decision: Mutex::new(decision),
            codes: Mutex::new(Vec::new()),
            asked: Mutex::new(Vec::new()),
            dismissed: Mutex::new(Vec::new()),
            delay: Mutex::new(Duration::ZERO),
        }
    }
}

#[async_trait]
impl ConsentPrompt for ScriptedConsent {
    async fn ask(&self, request: ConsentRequest) -> ConsentDecision {
        self.codes.lock().unwrap().push(request.short_auth_code);
        self.asked.lock().unwrap().push(request.id);
        let delay = *self.delay.lock().unwrap();
        tokio::time::sleep(delay).await;
        *self.decision.lock().unwrap()
    }

    fn dismiss(&self, id: &str) {
        self.dismissed.lock().unwrap().push(id.to_owned());
    }
}

#[derive(Default)]
pub struct MemoryTrust {
    pub devices: Mutex<Vec<TrustedDevice>>,
    /// Like a full disk: nothing can be saved.
    pub disk_is_full: AtomicBool,
}

impl MemoryTrust {
    pub fn trust(&self, viewer: &Viewer) {
        self.devices.lock().unwrap().push(TrustedDevice {
            device: DeviceInfo {
                fingerprint: viewer.fingerprint,
                name: DeviceName::new("Laptop").unwrap(),
                platform: Platform::Linux,
            },
            permissions: PermissionSet::all(),
            added_at_unix: 1,
            last_seen_unix: None,
        });
    }
}

impl TrustStore for MemoryTrust {
    fn find(&self, fingerprint: &DeviceFingerprint) -> Option<TrustedDevice> {
        self.devices
            .lock()
            .unwrap()
            .iter()
            .find(|d| d.device.fingerprint == *fingerprint)
            .cloned()
    }
    fn list(&self) -> Vec<TrustedDevice> {
        self.devices.lock().unwrap().clone()
    }
    fn add(&self, device: TrustedDevice) -> Result<(), StorageError> {
        self.devices.lock().unwrap().push(device);
        Ok(())
    }
    fn remove(&self, fingerprint: &DeviceFingerprint) -> Result<bool, StorageError> {
        if self.disk_is_full.load(Ordering::SeqCst) {
            return Err(StorageError::Io("disk full".to_owned()));
        }
        let mut devices = self.devices.lock().unwrap();
        let before = devices.len();
        devices.retain(|d| d.device.fingerprint != *fingerprint);
        Ok(before != devices.len())
    }
    fn mark_seen(&self, _fingerprint: &DeviceFingerprint, _unix_time: u64) {}
}

#[derive(Default)]
pub struct MemoryAudit {
    pub events: Mutex<Vec<AuditEvent>>,
}

impl AuditLog for MemoryAudit {
    fn record(&self, event: AuditEvent) {
        self.events.lock().unwrap().push(event);
    }
}

pub struct ChannelObserver<T>(pub mpsc::UnboundedSender<T>);

impl HostObserver for ChannelObserver<HostEvent> {
    fn on_host_event(&self, event: HostEvent) {
        let _ = self.0.send(event);
    }
}

impl ViewerObserver for ChannelObserver<ViewerEvent> {
    fn on_viewer_event(&self, event: ViewerEvent) {
        let _ = self.0.send(event);
    }
}

#[derive(Default)]
pub struct CountingSink {
    pub frames: AtomicU64,
    pub keyframes: AtomicU64,
}

impl VideoSink for CountingSink {
    fn on_frame(&self, frame: EncodedFrame) {
        self.frames.fetch_add(1, Ordering::SeqCst);
        if frame.keyframe {
            self.keyframes.fetch_add(1, Ordering::SeqCst);
        }
    }
}

// ---------- harness ----------

pub struct Host {
    pub service: HostService,
    pub address: SocketAddr,
    pub fingerprint: DeviceFingerprint,
    pub input: Arc<RecordingInjector>,
    pub clipboard: Arc<MemoryClipboard>,
    pub consent: Arc<ScriptedConsent>,
    pub trust: Arc<MemoryTrust>,
    pub audit: Arc<MemoryAudit>,
    pub events: mpsc::UnboundedReceiver<HostEvent>,
    pub downloads: tempfile::TempDir,
    pub listener: Arc<QuicListener>,
    pub closing: CancellationToken,
    pub serving: JoinHandle<()>,
}

pub fn start_host(policy_change: impl FnOnce(&mut HostPolicy), consent: ConsentDecision) -> Host {
    start_host_with_video(FakeVideo::default(), policy_change, consent)
}

pub fn start_host_with_video(
    video: FakeVideo,
    policy_change: impl FnOnce(&mut HostPolicy),
    consent: ConsentDecision,
) -> Host {
    let clipboard = Arc::new(MemoryClipboard::default());
    let copied_files = Some(clipboard.ports());
    start_host_with(video, clipboard, copied_files, policy_change, consent)
}

/// Without `copied_files` it is a phone or an older version.
pub fn start_host_with(
    video: FakeVideo,
    clipboard: Arc<MemoryClipboard>,
    copied_files: Option<CopiedFilesPorts>,
    policy_change: impl FnOnce(&mut HostPolicy),
    consent: ConsentDecision,
) -> Host {
    let identity = DeviceIdentity::generate().unwrap();
    let listener =
        Arc::new(QuicListener::bind_to(&identity, "127.0.0.1:0".parse().unwrap()).unwrap());
    let address = listener.local_address().unwrap();

    let mut policy = HostPolicy::new(DeviceName::new("Test Host").unwrap());
    policy.unattended_password = Some(Arc::new(PasswordVerifier::create(PASSWORD).unwrap()));
    policy_change(&mut policy);

    let input = Arc::new(RecordingInjector::default());
    let consent = Arc::new(ScriptedConsent::new(consent));
    let trust = Arc::new(MemoryTrust::default());
    let audit = Arc::new(MemoryAudit::default());
    let downloads = tempfile::tempdir().unwrap();
    let (events_tx, events) = mpsc::unbounded_channel();

    let service = HostService::new(
        HostDependencies {
            video: Arc::new(video),
            input: input.clone(),
            clipboard: Some(clipboard.clone()),
            copied_files,
            consent: consent.clone(),
            trust: trust.clone(),
            downloads: Arc::new(FolderDownloadStore::new(downloads.path().to_path_buf())),
            audit: audit.clone(),
            observer: Arc::new(ChannelObserver(events_tx)),
        },
        policy,
    );
    let serving = service.clone();
    let serve_listener: Arc<dyn Listener> = listener.clone();
    let closing = CancellationToken::new();
    let close = closing.clone();
    let serving = tokio::spawn(async move { serving.serve_until(serve_listener, close).await });

    Host {
        service,
        address,
        fingerprint: identity.fingerprint(),
        input,
        clipboard,
        consent,
        trust,
        audit,
        events,
        downloads,
        listener,
        closing,
        serving,
    }
}

pub struct Viewer {
    pub service: ViewerService,
    pub fingerprint: DeviceFingerprint,
    pub clipboard: Arc<MemoryClipboard>,
    pub downloads: tempfile::TempDir,
    pub identity_dir: PathBuf,
}

pub fn new_viewer() -> Viewer {
    let identity = DeviceIdentity::generate().unwrap();
    let dialer = Arc::new(QuicDialer::new(&identity).unwrap());
    let clipboard = Arc::new(MemoryClipboard::default());
    let copied_files = Some(clipboard.ports());
    new_viewer_with(dialer, identity.fingerprint(), clipboard, copied_files)
}

pub fn new_viewer_with(
    dialer: Arc<dyn Dialer>,
    fingerprint: DeviceFingerprint,
    clipboard: Arc<MemoryClipboard>,
    copied_files: Option<CopiedFilesPorts>,
) -> Viewer {
    let downloads = tempfile::tempdir().unwrap();
    let service = ViewerService::new(ViewerDependencies {
        dialer,
        device_name: DeviceName::new("Test Viewer").unwrap(),
        clipboard: Some(clipboard.clone()),
        copied_files,
        downloads: Arc::new(FolderDownloadStore::new(downloads.path().to_path_buf())),
    });
    Viewer {
        service,
        fingerprint,
        clipboard,
        identity_dir: downloads.path().to_path_buf(),
        downloads,
    }
}

pub struct Outputs {
    pub outputs: ViewerOutputs,
    pub events: mpsc::UnboundedReceiver<ViewerEvent>,
    pub sink: Arc<CountingSink>,
}

pub fn outputs() -> Outputs {
    let (tx, events) = mpsc::unbounded_channel();
    let sink = Arc::new(CountingSink::default());
    Outputs {
        outputs: ViewerOutputs {
            events: Arc::new(ChannelObserver(tx)),
            video: sink.clone(),
        },
        events,
        sink,
    }
}

pub fn request(address: SocketAddr, credentials: ViewerCredentials) -> ConnectRequest {
    ConnectRequest {
        address,
        expected_host: None,
        credentials,
        requested_permissions: PermissionSet::all(),
    }
}

pub fn password(text: &str) -> ViewerCredentials {
    ViewerCredentials::Password(zeroize::Zeroizing::new(text.to_owned()))
}

pub async fn connect(
    viewer: &Viewer,
    request: ConnectRequest,
) -> (Result<ViewerSession, ConnectError>, Outputs) {
    connect_until(viewer, request, &CancellationToken::new()).await
}

/// Like [`connect`], but gives up when `cancel` fires, as a person pressing Cancel would.
pub async fn connect_until(
    viewer: &Viewer,
    request: ConnectRequest,
    cancel: &CancellationToken,
) -> (Result<ViewerSession, ConnectError>, Outputs) {
    let out = outputs();
    let result = viewer
        .service
        .connect(request, out.outputs.clone(), cancel)
        .await;
    (result, out)
}

/// Why the viewer was not let in, as it was told.
pub fn refusal(result: Result<ViewerSession, ConnectError>) -> CloseReason {
    match result {
        Err(ConnectError::Rejected { reason, .. }) => reason,
        other => panic!("let in, or not told why: {other:?}"),
    }
}

/// Why the session ended, as the viewer was told.
pub async fn end_of(out: &mut Outputs) -> CloseReason {
    let ended = |event: &ViewerEvent| matches!(event, ViewerEvent::Disconnected { .. });
    let ViewerEvent::Disconnected { reason } = wait_for(&mut out.events, ended).await else {
        unreachable!()
    };
    reason
}

/// Waits until an event matching `predicate` arrives.
pub async fn wait_for<T: std::fmt::Debug>(
    events: &mut mpsc::UnboundedReceiver<T>,
    predicate: impl Fn(&T) -> bool,
) -> T {
    tokio::time::timeout(WAIT, async {
        loop {
            let event = events.recv().await.expect("event channel closed");
            if predicate(&event) {
                return event;
            }
        }
    })
    .await
    .expect("timed out waiting for event")
}

/// Polls `check` until it returns true.
pub async fn eventually(check: impl Fn() -> bool) {
    tokio::time::timeout(WAIT, async {
        while !check() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("condition never became true");
}
