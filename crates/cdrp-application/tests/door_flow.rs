//! Viewers at the door of a host: settings that change while they wait, and a door that closes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_application::host::HostPolicy;
use cdrp_application::ports::{ConsentDecision, Dialer, HostEvent, Listener, ViewerEvent};
use cdrp_application::viewer::{ConnectError, ViewerCredentials, ViewerSession};
use cdrp_domain::{CloseReason, PROTOCOL_VERSION, Permission, PermissionSet};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use cdrp_security::DeviceIdentity;
use cdrp_transport::{QuicDialer, QuicListener};
use support::*;

const YES_ALWAYS: ConsentDecision = ConsentDecision::Accept {
    permissions: PermissionSet::all(),
    trust_device: true,
};

/// A host where nobody answers the question.
fn host_that_does_not_answer() -> Host {
    let host = start_host(|_| {}, YES_ALWAYS);
    *host.consent.delay.lock().unwrap() = WAIT * 2;
    host
}

/// Why the viewer was not let in, as it was told.
fn refusal(result: Result<ViewerSession, ConnectError>) -> CloseReason {
    match result {
        Err(ConnectError::Rejected { reason, .. }) => reason,
        other => panic!("let in, or not told why: {other:?}"),
    }
}

/// Asks to connect, does something at the host while the question is open, and tells how it ended.
async fn ask_and_meanwhile(host: &Host, change: impl Fn()) -> CloseReason {
    let viewer = new_viewer();
    let connecting = connect(&viewer, request(host.address, ViewerCredentials::Attended));
    let meanwhile = async {
        eventually(|| !host.consent.asked.lock().unwrap().is_empty()).await;
        change();
    };
    let ((result, _), ()) = tokio::join!(connecting, meanwhile);
    refusal(result)
}

fn question_was_taken_away(host: &Host) -> bool {
    *host.consent.dismissed.lock().unwrap() == *host.consent.asked.lock().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_goes_away_when_asking_is_switched_off() {
    let host = host_that_does_not_answer();
    let reason = ask_and_meanwhile(&host, || {
        host.service.update_policy(HostPolicy {
            allow_attended: false,
            ..host.service.policy()
        });
    })
    .await;
    assert_eq!(reason, CloseReason::AuthenticationFailed);
    assert!(question_was_taken_away(&host));
    assert!(host.trust.devices.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_goes_away_when_the_door_closes() {
    let host = host_that_does_not_answer();
    let reason = ask_and_meanwhile(&host, || host.closing.cancel()).await;
    assert_eq!(reason, CloseReason::ConsentDenied);
    assert!(question_was_taken_away(&host));
    assert!(host.trust.devices.lock().unwrap().is_empty());
}

/// On Wayland the person is asked for a screen after the viewer was let in.
#[tokio::test(flavor = "multi_thread")]
async fn a_right_switched_off_while_the_screen_is_chosen_is_not_given() {
    let video = FakeVideo {
        ask_which_screen: true,
        ..FakeVideo::default()
    };
    let opening = Arc::clone(&video.opening);
    let mut host = start_host_with_video(video, |_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    let connecting = connect(&viewer, request(host.address, password(PASSWORD)));
    let service = host.service.clone();
    let choosing = async {
        eventually(|| opening.asked.load(Ordering::SeqCst)).await;
        service.update_policy(HostPolicy {
            clipboard_enabled: false,
            ..service.policy()
        });
        opening.chosen.store(true, Ordering::SeqCst);
    };
    let ((session, _out), ()) = tokio::join!(connecting, choosing);

    let expected = PermissionSet::all().without(Permission::Clipboard);
    assert_eq!(session.unwrap().permissions(), expected);
    let started = |event: &HostEvent| matches!(event, HostEvent::SessionStarted(_));
    let HostEvent::SessionStarted(info) = wait_for(&mut host.events, started).await else {
        unreachable!()
    };
    assert_eq!(info.permissions, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_door_that_closes_stops_the_choice_of_a_screen() {
    let video = FakeVideo {
        ask_which_screen: true,
        ..FakeVideo::default()
    };
    let opening = Arc::clone(&video.opening);
    let mut host = start_host_with_video(video, |_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    let connecting = connect(&viewer, request(host.address, password(PASSWORD)));
    let closing = async {
        eventually(|| opening.asked.load(Ordering::SeqCst)).await;
        host.closing.cancel();
    };
    let ((result, _), ()) = tokio::join!(connecting, closing);

    assert_eq!(refusal(result), CloseReason::HostDisconnected);
    eventually(|| opening.cancelled.load(Ordering::SeqCst)).await;
    assert!(host.events.try_recv().is_err(), "no session was announced");
}

/// Why the session ended, as the viewer was told.
async fn end_of(out: &mut Outputs) -> CloseReason {
    let ended = |event: &ViewerEvent| matches!(event, ViewerEvent::Disconnected { .. });
    let ViewerEvent::Disconnected { reason } = wait_for(&mut out.events, ended).await else {
        unreachable!()
    };
    reason
}

#[tokio::test(flavor = "multi_thread")]
async fn a_door_that_closes_tells_everybody_and_lets_nobody_in() {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let (first, second, late) = (new_viewer(), new_viewer(), new_viewer());
    let (one, mut one_out) = connect(&first, request(host.address, password(PASSWORD))).await;
    let (two, mut two_out) = connect(&second, request(host.address, password(PASSWORD))).await;
    let _sessions = (one.unwrap(), two.unwrap());

    host.closing.cancel();
    tokio::select! {
        (too_late, _) = connect(&late, request(host.address, password(PASSWORD))) => {
            assert!(too_late.is_err());
        }
        closed = &mut host.serving => closed.unwrap(),
    }

    assert_eq!(end_of(&mut one_out).await, CloseReason::HostDisconnected);
    assert_eq!(end_of(&mut two_out).await, CloseReason::HostDisconnected);
    assert!(host.service.sessions().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_door_closes_at_once_when_nobody_is_there() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let started = Instant::now();
    host.closing.cancel();
    host.serving.await.unwrap();
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_door_does_not_wait_long_for_someone_who_does_not_answer() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let identity = DeviceIdentity::generate().unwrap();
    let silent = QuicDialer::new(&identity).unwrap();
    let connection = silent.dial(host.address).await.unwrap();
    let control = StreamKind::Control;
    let max = control.max_message_bytes();
    let (mut send, mut recv) = connection.open_bidirectional(control).await.unwrap();
    let hello = pb::Hello {
        protocol_version: PROTOCOL_VERSION,
        auth_method: pb::AuthMethod::Password.into(),
        ..pb::Hello::default()
    };
    let hello = pb::ControlMessage {
        body: Some(Body::Hello(hello)),
    };
    write_message(&mut send, &hello, max).await.unwrap();
    let answer: Option<pb::ControlMessage> = read_message(&mut recv, max).await.unwrap();
    assert!(answer.is_some(), "the host waits for the password now");

    let started = Instant::now();
    host.closing.cancel();
    host.serving.await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    connection.closed().await;
}

/// A person who changes the port has two doors for a moment.
#[tokio::test(flavor = "multi_thread")]
async fn a_door_that_closes_leaves_the_people_of_another_door_alone() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let identity = DeviceIdentity::generate().unwrap();
    let any_port = "127.0.0.1:0".parse().unwrap();
    let other_door = Arc::new(QuicListener::bind_to(&identity, any_port).unwrap());
    let other_address = other_door.local_address().unwrap();
    let service = host.service.clone();
    tokio::spawn(async move {
        let stays_open = CancellationToken::new();
        service.serve_until(other_door, stays_open).await;
    });
    let viewer = new_viewer();
    let (session, out) = connect(&viewer, request(other_address, password(PASSWORD))).await;
    let session = session.unwrap();

    host.closing.cancel();
    host.serving.await.unwrap();

    let frames = out.sink.frames.load(Ordering::SeqCst);
    eventually(|| out.sink.frames.load(Ordering::SeqCst) > frames + 5).await;
    assert!(session.is_active());
}
