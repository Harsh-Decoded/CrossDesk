//! Drives two `CrossDeskCore`s the way the mobile apps do: one hosts, one views.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossdesk_ffi::*;

struct FakeSource {
    counter: AtomicU64,
}

impl FrameSource for FakeSource {
    fn monitors(&self) -> Vec<FfiMonitor> {
        vec![FfiMonitor {
            id: 0,
            name: "Phone".into(),
            width: 1080,
            height: 2400,
            primary: true,
        }]
    }
    fn start(&self, _: u32, _: u32, _: u32) -> Result<(), FfiError> {
        Ok(())
    }
    fn next_frame(&self) -> Option<FfiFrame> {
        std::thread::sleep(Duration::from_millis(20));
        let n = self.counter.fetch_add(1, Ordering::SeqCst);
        Some(FfiFrame {
            data: vec![0, 0, 0, 1, 0x65],
            keyframe: n == 0,
            width: 1080,
            height: 2400,
            timestamp_us: n,
        })
    }
    fn request_keyframe(&self) {}
    fn update_settings(&self, _: u32, _: u32) {}
    fn stop(&self) {}
}

struct FakeFactory;
impl FrameSourceFactory for FakeFactory {
    fn create(&self) -> Result<Arc<dyn FrameSource>, FfiError> {
        Ok(Arc::new(FakeSource {
            counter: AtomicU64::new(0),
        }))
    }
}

#[derive(Default)]
struct RecordingInput(Mutex<Vec<FfiInputEvent>>);
impl InputSink for RecordingInput {
    fn inject(&self, event: FfiInputEvent, _: u32, _: u32) -> Result<(), FfiError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

struct Deny;
impl ConsentHandler for Deny {
    fn ask(&self, request: FfiConsentRequest) -> FfiConsentDecision {
        FfiConsentDecision {
            allow: false,
            permissions: request.requested,
            trust_device: false,
        }
    }
    fn dismiss(&self, _request_id: String) {}
}

struct NoHostEvents;
impl HostListener for NoHostEvents {
    fn on_event(&self, _: FfiHostEvent) {}
}

#[derive(Default)]
struct CountingViewer(AtomicU64);
impl ViewerListener for CountingViewer {
    fn on_frame(&self, _: FfiFrame) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn on_event(&self, _: FfiViewerEvent) {}
}

fn wait_until(check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "condition not met in time");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn phone_host_and_viewer_talk_through_the_ffi() {
    let host_dir = tempfile::tempdir().unwrap();
    let viewer_dir = tempfile::tempdir().unwrap();
    let host =
        CrossDeskCore::new(host_dir.path().display().to_string(), "Pixel".into(), None).unwrap();
    let viewer =
        CrossDeskCore::new(viewer_dir.path().display().to_string(), "iPad".into(), None).unwrap();

    host.set_unattended_password("long secret phrase".into())
        .unwrap();
    let input = Arc::new(RecordingInput::default());
    let config = FfiHostConfig {
        port: 47811,
        allow_attended: true,
        clipboard_enabled: true,
        file_transfer_enabled: true,
    };
    host.start_hosting(
        config,
        Arc::new(FakeFactory),
        input.clone(),
        Arc::new(Deny),
        Arc::new(NoHostEvents),
    )
    .unwrap();

    let frames = Arc::new(CountingViewer::default());
    let session = viewer
        .connect(
            "127.0.0.1:47811".into(),
            FfiAuthMethod::Password,
            Some("long secret phrase".into()),
            true,
            frames.clone(),
        )
        .unwrap();
    assert_eq!(session.info().host.name, "Pixel");
    wait_until(|| frames.0.load(Ordering::SeqCst) >= 3);

    assert!(
        session
            .send_input(FfiInputEvent::Pointer { x: 0.5, y: 0.5 })
            .unwrap()
    );
    wait_until(|| !input.0.lock().unwrap().is_empty());
    assert_eq!(host.host_sessions().len(), 1);
    assert_eq!(viewer.saved_hosts().len(), 1);

    viewer.disconnect();
    wait_until(|| host.host_sessions().is_empty());

    let refused = viewer.connect(
        "127.0.0.1:47811".into(),
        FfiAuthMethod::Attended,
        None,
        false,
        frames,
    );
    assert!(refused.is_err());
    host.stop_hosting();
}

#[test]
fn weak_passwords_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let core = CrossDeskCore::new(dir.path().display().to_string(), "x".into(), None).unwrap();
    assert!(core.set_unattended_password("short".into()).is_err());
    assert!(!core.has_unattended_password());
}

/// Behaves like the Android host's prompt: waits for an answer until the core dismisses it.
#[derive(Default)]
struct WaitingPrompt {
    asked: Mutex<Vec<String>>,
    dismissed: Mutex<Vec<String>>,
}

impl ConsentHandler for WaitingPrompt {
    fn ask(&self, request: FfiConsentRequest) -> FfiConsentDecision {
        self.asked.lock().unwrap().push(request.id.clone());
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline && !self.dismissed.lock().unwrap().contains(&request.id) {
            std::thread::sleep(Duration::from_millis(10));
        }
        FfiConsentDecision {
            allow: false,
            permissions: request.requested,
            trust_device: false,
        }
    }

    fn dismiss(&self, request_id: String) {
        self.dismissed.lock().unwrap().push(request_id);
    }
}

/// Counts what reaches the app.
#[derive(Default)]
struct EventLog(AtomicU64);

impl ViewerListener for EventLog {
    fn on_frame(&self, _: FfiFrame) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn on_event(&self, _: FfiViewerEvent) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn core(dir: &tempfile::TempDir, name: &str) -> Arc<CrossDeskCore> {
    CrossDeskCore::new(dir.path().display().to_string(), name.into(), None).unwrap()
}

/// A phone sharing its screen on `port`, with `prompt` asking its owner.
fn phone_host(
    dir: &tempfile::TempDir,
    port: u16,
    prompt: Arc<WaitingPrompt>,
) -> Arc<CrossDeskCore> {
    let host = core(dir, "Pixel");
    host.set_unattended_password("long secret phrase".into())
        .unwrap();
    let config = FfiHostConfig {
        port,
        allow_attended: true,
        clipboard_enabled: true,
        file_transfer_enabled: true,
    };
    host.start_hosting(
        config,
        Arc::new(FakeFactory),
        Arc::new(RecordingInput::default()),
        prompt,
        Arc::new(NoHostEvents),
    )
    .unwrap();
    host
}

#[test]
fn cancelling_closes_the_hosts_question_and_silences_the_app() {
    let (host_dir, viewer_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let prompt = Arc::new(WaitingPrompt::default());
    let host = phone_host(&host_dir, 47812, prompt.clone());
    let viewer = core(&viewer_dir, "iPad");
    let events = Arc::new(EventLog::default());

    let connecting = {
        let (viewer, events) = (viewer.clone(), events.clone());
        std::thread::spawn(move || {
            viewer.connect(
                "127.0.0.1:47812".into(),
                FfiAuthMethod::Attended,
                None,
                false,
                events,
            )
        })
    };
    wait_until(|| prompt.asked.lock().unwrap().len() == 1);
    let heard_before_cancel = events.0.load(Ordering::SeqCst);
    viewer.disconnect();

    assert!(matches!(
        connecting.join().unwrap(),
        Err(FfiError::Cancelled)
    ));
    wait_until(|| *prompt.dismissed.lock().unwrap() == *prompt.asked.lock().unwrap());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(events.0.load(Ordering::SeqCst), heard_before_cancel);
    assert!(host.host_sessions().is_empty());
    host.stop_hosting();
}

#[test]
fn a_new_connection_replaces_the_one_waiting_for_an_answer() {
    let (host_dir, viewer_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let prompt = Arc::new(WaitingPrompt::default());
    let host = phone_host(&host_dir, 47813, prompt.clone());
    let viewer = core(&viewer_dir, "iPad");

    let first = {
        let viewer = viewer.clone();
        std::thread::spawn(move || {
            viewer.connect(
                "127.0.0.1:47813".into(),
                FfiAuthMethod::Attended,
                None,
                false,
                Arc::new(EventLog::default()),
            )
        })
    };
    wait_until(|| prompt.asked.lock().unwrap().len() == 1);
    let second = viewer.connect(
        "127.0.0.1:47813".into(),
        FfiAuthMethod::Password,
        Some("long secret phrase".into()),
        false,
        Arc::new(EventLog::default()),
    );

    assert!(matches!(first.join().unwrap(), Err(FfiError::Cancelled)));
    assert!(second.is_ok());
    assert_eq!(
        *prompt.dismissed.lock().unwrap(),
        *prompt.asked.lock().unwrap()
    );
    wait_until(|| host.host_sessions().len() == 1);
    viewer.disconnect();
    wait_until(|| host.host_sessions().is_empty());
    host.stop_hosting();
}

#[test]
fn desktop_viewer_cancelling_closes_the_phones_question() {
    use cdrp_application::CancellationToken;
    use cdrp_application::ports::{VideoSink, ViewerEvent, ViewerObserver};
    use cdrp_application::viewer::{
        ConnectError, ConnectRequest, ViewerCredentials, ViewerDependencies, ViewerOutputs,
        ViewerService,
    };
    use cdrp_domain::{DeviceName, EncodedFrame, PermissionSet};

    struct Ignore;
    impl ViewerObserver for Ignore {
        fn on_viewer_event(&self, _: ViewerEvent) {}
    }
    impl VideoSink for Ignore {
        fn on_frame(&self, _: EncodedFrame) {}
    }

    let (host_dir, viewer_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let prompt = Arc::new(WaitingPrompt::default());
    let host = phone_host(&host_dir, 47814, prompt.clone());

    // Built like the desktop app's viewer (apps/desktop/src-tauri/src/state.rs).
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let identity = cdrp_security::DeviceIdentity::generate().unwrap();
    let dialer = runtime
        .block_on(async { cdrp_transport::QuicDialer::new(&identity) })
        .unwrap();
    let service = ViewerService::new(ViewerDependencies {
        dialer: Arc::new(dialer),
        device_name: DeviceName::new("Desktop").unwrap(),
        clipboard: None,
        downloads: Arc::new(cdrp_storage::FolderDownloadStore::new(
            viewer_dir.path().to_path_buf(),
        )),
    });
    let request = ConnectRequest {
        address: "127.0.0.1:47814".parse().unwrap(),
        expected_host: None,
        credentials: ViewerCredentials::Attended,
        requested_permissions: PermissionSet::all(),
    };
    let outputs = ViewerOutputs {
        events: Arc::new(Ignore),
        video: Arc::new(Ignore),
    };
    // Closing the session window cancels its connection this way.
    let cancel = CancellationToken::new();
    let press_cancel = {
        let (cancel, prompt) = (cancel.clone(), prompt.clone());
        std::thread::spawn(move || {
            wait_until(|| prompt.asked.lock().unwrap().len() == 1);
            cancel.cancel();
        })
    };
    let result = runtime.block_on(service.connect(request, outputs, &cancel));
    press_cancel.join().unwrap();

    assert!(matches!(result, Err(ConnectError::Cancelled)));
    wait_until(|| *prompt.dismissed.lock().unwrap() == *prompt.asked.lock().unwrap());
    assert!(host.host_sessions().is_empty());
    host.stop_hosting();
}

#[test]
fn disconnect_stops_a_connection_still_being_made() {
    let dir = tempfile::tempdir().unwrap();
    let viewer = core(&dir, "Phone");
    let started = Instant::now();
    let connecting = {
        let viewer = viewer.clone();
        // Nothing listens there: without Cancel this would wait for the network timeout.
        std::thread::spawn(move || {
            viewer.connect(
                "127.0.0.1:47899".into(),
                FfiAuthMethod::Attended,
                None,
                false,
                Arc::new(EventLog::default()),
            )
        })
    };
    std::thread::sleep(Duration::from_millis(200));
    viewer.disconnect();

    assert!(matches!(
        connecting.join().unwrap(),
        Err(FfiError::Cancelled)
    ));
    assert!(started.elapsed() < Duration::from_secs(2));
}
