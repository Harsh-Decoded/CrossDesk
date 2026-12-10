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
            ConnectAttempt::new(),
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

    session.disconnect();
    wait_until(|| host.host_sessions().is_empty());

    let refused = viewer.connect(
        "127.0.0.1:47811".into(),
        FfiAuthMethod::Attended,
        None,
        false,
        frames,
        ConnectAttempt::new(),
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

#[test]
fn a_cancelled_attempt_stops_connecting_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let viewer =
        CrossDeskCore::new(dir.path().display().to_string(), "Phone".into(), None).unwrap();
    let attempt = ConnectAttempt::new();
    attempt.cancel();

    let started = Instant::now();
    // Nothing listens there: without the cancel this would wait for the network timeout.
    let result = viewer.connect(
        "127.0.0.1:47899".into(),
        FfiAuthMethod::Attended,
        None,
        false,
        Arc::new(CountingViewer::default()),
        attempt,
    );
    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
}
