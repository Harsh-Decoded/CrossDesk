//! A peer that does not read, or that opens streams nobody knows. It must not keep this side from
//! ending the session, or from going on.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{
    ByteSender, ClipboardPort, ConsentDecision, HostEvent, IncomingStream, PeerConnection,
    SystemError,
};
use cdrp_application::sound::SoundPartners;
use cdrp_application::viewer::{
    ViewerCredentials, ViewerDependencies, ViewerService, ViewerSession, ViewerSound,
};
use cdrp_domain::{
    CloseReason, DeviceFingerprint, DeviceName, InputEvent, Permission, PermissionSet, SessionId,
};
use cdrp_protocol::convert::input_to_wire;
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{FrameError, StreamKind, pb, write_message};
use cdrp_storage::FolderDownloadStore;
use support::pipes::{OneHost, OneVisitor, PipeEnd, Talk, hello, pipe};
use support::*;
use tokio::sync::Semaphore;
use tokio::time::Instant;

const VIEWER: [u8; 32] = [3; 32];
/// More than the host keeps for a viewer that does not read.
const MANY: u64 = 200;
/// Longer than a side waits for the other one to take a message.
const TOO_LONG: Duration = Duration::from_secs(31);

// ---------- a viewer that does not read ----------

/// A viewer that somebody let in.
struct Visitor {
    connection: Arc<PipeEnd>,
    talk: Talk,
}

impl Visitor {
    /// Comes to a host whose person says yes, and reads the first two answers.
    async fn come(host: &Host) -> Self {
        Self::come_while_open(host, CancellationToken::new()).await
    }

    /// The host closes its door when `closing` fires.
    async fn come_while_open(host: &Host, closing: CancellationToken) -> Self {
        let (connection, host_end) = pipe(DeviceFingerprint::from_bytes(VIEWER));
        let service = host.service.clone();
        let door = Arc::new(OneVisitor::new(host_end));
        tokio::spawn(async move { service.serve_until(door, closing).await });
        let control = connection.open_bidirectional(StreamKind::Control).await;
        let (send, recv) = control.unwrap();
        let mut talk = Talk { send, recv };
        talk.say(hello(pb::AuthMethod::Attended)).await;
        assert!(matches!(talk.hear().await, Body::HelloAck(_)));
        assert!(matches!(talk.hear().await, Body::AuthResult(result) if result.granted));
        Self { connection, talk }
    }

    /// Asks for many answers and takes none of them.
    async fn ask_without_listening(&mut self) {
        let asking = async {
            for nonce in 0..MANY {
                self.talk.say(Body::Ping(pb::Ping { nonce })).await;
            }
        };
        let asked = tokio::time::timeout(WAIT, asking).await;
        asked.expect("the host must go on listening");
    }

    /// Why the host closed the connection.
    async fn thrown_out(&self) -> Option<CloseReason> {
        let closed = tokio::time::timeout(WAIT, self.connection.closed()).await;
        closed.expect("the host must close the connection");
        self.connection.closed_by_peer()
    }
}

fn friendly_host() -> Host {
    let yes = ConsentDecision::Accept {
        permissions: PermissionSet::all(),
        trust_device: true,
    };
    start_host(|_| {}, yes)
}

async fn session_started(host: &mut Host) -> SessionId {
    let started = |event: &HostEvent| matches!(event, HostEvent::SessionStarted(_));
    let HostEvent::SessionStarted(info) = wait_for(&mut host.events, started).await else {
        unreachable!()
    };
    info.session_id
}

/// Why the session ended, as the person at the host was told.
async fn end_at(host: &mut Host) -> CloseReason {
    let ended = |event: &HostEvent| matches!(event, HostEvent::SessionEnded { .. });
    let HostEvent::SessionEnded { reason, .. } = wait_for(&mut host.events, ended).await else {
        unreachable!()
    };
    reason
}

/// A person at the host does something to get rid of a viewer that does not read.
async fn get_rid_of_it(how: impl FnOnce(&Host, SessionId), expected: CloseReason) {
    let mut host = friendly_host();
    let mut visitor = Visitor::come(&host).await;
    let session = session_started(&mut host).await;
    visitor.ask_without_listening().await;

    how(&host, session);

    assert_eq!(end_at(&mut host).await, expected);
    assert!(host.service.sessions().is_empty());
    assert_eq!(visitor.thrown_out().await, Some(expected));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_can_be_ended_when_the_viewer_does_not_read() {
    let end = |host: &Host, session: SessionId| assert!(host.service.end_session(&session));
    get_rid_of_it(end, CloseReason::HostDisconnected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn all_sessions_can_be_ended_when_a_viewer_does_not_read() {
    let end_all = |host: &Host, _| host.service.end_all_sessions();
    get_rid_of_it(end_all, CloseReason::HostDisconnected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_can_be_removed_when_it_does_not_read() {
    let remove = |host: &Host, _| {
        let device = DeviceFingerprint::from_bytes(VIEWER);
        assert!(host.service.revoke_device(&device).unwrap());
    };
    get_rid_of_it(remove, CloseReason::DeviceRevoked).await;
}

#[tokio::test(start_paused = true)]
async fn a_viewer_that_does_not_read_is_told_why_the_door_closes() {
    let mut host = friendly_host();
    let closing = CancellationToken::new();
    let mut visitor = Visitor::come_while_open(&host, closing.clone()).await;
    session_started(&mut host).await;
    visitor.ask_without_listening().await;

    closing.cancel();

    let reason = visitor.thrown_out().await;
    assert_eq!(reason, Some(CloseReason::HostDisconnected));
}

/// This one stops reading before it even knows that the session started.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_can_be_ended_before_the_viewer_knows_that_it_started() {
    let mut host = friendly_host();
    let visitor = Visitor::come(&host).await;
    let session = session_started(&mut host).await;
    assert!(host.service.end_session(&session));
    assert_eq!(end_at(&mut host).await, CloseReason::HostDisconnected);
    let reason = visitor.thrown_out().await;
    assert_eq!(reason, Some(CloseReason::HostDisconnected));
}

#[tokio::test(start_paused = true)]
async fn a_viewer_that_never_reads_does_not_stay() {
    let mut host = friendly_host();
    let mut visitor = Visitor::come(&host).await;
    session_started(&mut host).await;
    visitor.ask_without_listening().await;
    tokio::time::advance(TOO_LONG).await;
    assert_eq!(end_at(&mut host).await, CloseReason::NetworkLost);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_passes_over_a_stream_that_it_does_not_know() {
    let mut host = friendly_host();
    let visitor = Visitor::come(&host).await;
    session_started(&mut host).await;
    visitor.connection.open_strange_stream();

    let input = visitor.connection.open_unidirectional(StreamKind::Input);
    let typed = InputEvent::Text("a".to_owned());
    let max = StreamKind::Input.max_message_bytes();
    write_message(&mut input.await.unwrap(), &input_to_wire(&typed), max)
        .await
        .unwrap();
    eventually(|| host.input.events.lock().unwrap().contains(&typed)).await;
}

/// The app of the viewer looks at its rights itself, but the host must not depend on that.
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_that_may_not_hear_gets_no_sound_when_it_asks() {
    let without_sound = ConsentDecision::Accept {
        permissions: PermissionSet::all().without(Permission::Sound),
        trust_device: false,
    };
    let mut host = start_host(|_| {}, without_sound);
    let mut visitor = Visitor::come(&host).await;
    let session = session_started(&mut host).await;
    let on = pb::SoundSwitch { on: true };
    visitor.talk.say(Body::SoundSwitch(on)).await;
    visitor.talk.say(Body::Ping(pb::Ping { nonce: 1 })).await;
    while !matches!(visitor.talk.hear().await, Body::Pong(_)) {}
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(host.music.recordings.load(Ordering::SeqCst), 0);

    // It asked already, so the right is all that is missing.
    let everything = PermissionSet::all();
    assert!(host.service.set_session_permissions(&session, everything));
    eventually(|| host.music.is_recorded.load(Ordering::SeqCst)).await;
}

// ---------- a host that does not read ----------

/// The host's side of a session that started. It does nothing any more by itself.
struct DeafHost {
    connection: Arc<PipeEnd>,
    talk: Talk,
}

async fn let_in(connection: Arc<PipeEnd>) -> DeafHost {
    let control = connection.accept_stream().await.unwrap();
    let IncomingStream::Bidirectional { send, recv, .. } = control else {
        panic!("the control stream comes first");
    };
    let mut talk = Talk { send, recv };
    assert!(matches!(talk.hear().await, Body::Hello(_)));
    let ack = pb::HelloAck {
        viewer_trusted: true,
        ..pb::HelloAck::default()
    };
    talk.say(Body::HelloAck(ack)).await;
    // All that hosts from before sound know.
    let permissions = PermissionSet::all().without(Permission::Sound).bits();
    let granted = pb::AuthResult {
        granted: true,
        permissions,
        ..pb::AuthResult::default()
    };
    talk.say(Body::AuthResult(granted)).await;
    let started = pb::SessionStarted {
        session_id: vec![1; 16],
        permissions,
        ..pb::SessionStarted::default()
    };
    talk.say(Body::SessionStarted(started)).await;
    DeafHost { connection, talk }
}

async fn visit_a_deaf_host(
    clipboard: Option<Arc<dyn ClipboardPort>>,
) -> (ViewerSession, Outputs, DeafHost) {
    let (viewer_end, host_end) = pipe(DeviceFingerprint::from_bytes(VIEWER));
    let viewer = ViewerService::new(ViewerDependencies {
        dialer: Arc::new(OneHost(viewer_end)),
        device_name: DeviceName::new("Test Viewer").unwrap(),
        clipboard,
        copied_files: None,
        sound: Some(ViewerSound {
            player: Arc::new(Loudspeaker::default()),
            partners: SoundPartners::new(DeviceFingerprint::from_bytes(VIEWER)),
        }),
        downloads: Arc::new(FolderDownloadStore::new(std::env::temp_dir())),
    });
    let out = outputs();
    let address = "127.0.0.1:1".parse().unwrap();
    let never = CancellationToken::new();
    let request = request(address, ViewerCredentials::Attended);
    let connecting = viewer.connect(request, out.outputs.clone(), &never);
    let (session, host) = tokio::join!(connecting, let_in(host_end));
    (session.unwrap(), out, host)
}

/// Versions up to 1.4.0 end the session when they get a message that they do not know.
#[tokio::test(start_paused = true)]
async fn an_older_host_never_hears_about_the_mouse_pointer_or_sound() {
    let (session, _out, mut host) = visit_a_deaf_host(None).await;
    assert!(!session.can_hide_pointer());
    session.show_pointer(false);
    session.set_sound(false);
    session.set_sound(true);
    // Longer than it would take to say it.
    tokio::time::sleep(Duration::from_secs(1)).await;
    session.request_keyframe();
    assert!(matches!(host.talk.hear().await, Body::RequestKeyframe(_)));
}

/// Fills everything that waits for the host.
async fn talk_to_the_wall(session: &ViewerSession) {
    for _ in 0..MANY {
        session.request_keyframe();
        session.send_input(InputEvent::Text("a".to_owned()));
    }
    tokio::task::yield_now().await;
}

#[tokio::test(start_paused = true)]
async fn the_viewer_sees_the_end_at_once_when_it_leaves_a_host_that_does_not_answer() {
    let (session, mut out, host) = visit_a_deaf_host(None).await;
    talk_to_the_wall(&session).await;

    let left = Instant::now();
    session.disconnect();
    assert_eq!(end_of(&mut out).await, CloseReason::ViewerDisconnected);
    assert_eq!(left.elapsed(), Duration::ZERO);

    host.connection.closed().await;
    let reason = host.connection.closed_by_peer();
    assert_eq!(reason, Some(CloseReason::ViewerDisconnected));
}

#[tokio::test(start_paused = true)]
async fn the_viewer_sees_the_end_at_once_when_the_network_is_gone() {
    let (session, mut out, host) = visit_a_deaf_host(None).await;
    talk_to_the_wall(&session).await;
    let gone = Instant::now();
    host.connection.lose();
    assert_eq!(end_of(&mut out).await, CloseReason::NetworkLost);
    assert_eq!(gone.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn a_host_that_only_closes_the_connection_is_understood() {
    let (_session, mut out, host) = visit_a_deaf_host(None).await;
    host.connection.close(CloseReason::DeviceRevoked);
    assert_eq!(end_of(&mut out).await, CloseReason::DeviceRevoked);
}

/// Writing never comes back, as when another program holds the clipboard.
struct StuckClipboard {
    writing: Arc<Semaphore>,
    release: std::sync::Mutex<std_mpsc::Receiver<()>>,
}

impl ClipboardPort for StuckClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        Ok(None)
    }
    fn write_text(&self, _: &str) -> Result<(), SystemError> {
        self.writing.add_permits(1);
        let _ = self.release.lock().unwrap().recv();
        Ok(())
    }
}

#[tokio::test(start_paused = true)]
async fn a_stuck_clipboard_does_not_hold_up_the_end() {
    let writing = Arc::new(Semaphore::new(0));
    let (release, released) = std_mpsc::channel();
    let clipboard = StuckClipboard {
        writing: Arc::clone(&writing),
        release: released.into(),
    };
    let (session, mut out, mut host) = visit_a_deaf_host(Some(Arc::new(clipboard))).await;
    let text = "copied there".to_owned();
    host.talk
        .say(Body::Clipboard(pb::ClipboardUpdate { text, copy: 0 }))
        .await;
    let _started = writing.acquire().await.unwrap();

    session.disconnect();
    assert_eq!(end_of(&mut out).await, CloseReason::ViewerDisconnected);
    drop(release);
}

/// Opens a stream for pictures and sends the first one. Ends when the viewer took it.
async fn show_a_picture(host: &DeafHost) -> ByteSender {
    let video = host.connection.open_unidirectional(StreamKind::Video);
    let mut video = video.await.unwrap();
    send_picture(&mut video).await.unwrap();
    video
}

async fn send_picture(video: &mut ByteSender) -> Result<(), FrameError> {
    let frame = pb::VideoFrame {
        data: vec![0; 100],
        ..pb::VideoFrame::default()
    };
    let max = StreamKind::Video.max_message_bytes();
    write_message(video, &frame, max).await
}

#[tokio::test(start_paused = true)]
async fn the_viewer_passes_over_a_stream_that_it_does_not_know() {
    let (_session, out, host) = visit_a_deaf_host(None).await;
    host.connection.open_strange_stream();
    show_a_picture(&host).await;
    eventually(|| out.sink.frames.load(Ordering::SeqCst) == 1).await;
}

#[tokio::test(start_paused = true)]
async fn nobody_can_flood_the_other_side_with_strange_streams() {
    let (session, out, host) = visit_a_deaf_host(None).await;
    let mut running = show_a_picture(&host).await;
    for _ in 0..MANY {
        host.connection.open_strange_stream();
    }
    let shown = tokio::time::timeout(TOO_LONG, show_a_picture(&host)).await;
    assert!(shown.is_err(), "no more streams are taken");
    assert!(session.is_active());

    send_picture(&mut running).await.expect("what runs goes on");
    eventually(|| out.sink.frames.load(Ordering::SeqCst) == 2).await;
}
