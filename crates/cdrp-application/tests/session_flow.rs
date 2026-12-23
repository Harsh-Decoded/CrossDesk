//! End-to-end host <-> viewer tests over real QUIC on localhost.
#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use cdrp_application::host::HostPolicy;
use cdrp_application::ports::{
    AuditEvent, ConsentDecision, HostEvent, OutgoingFile, TransferState, TransferUpdate,
    TrustStore, ViewerEvent,
};
use cdrp_application::viewer::{ConnectError, ViewerCredentials};
use cdrp_application::{CancellationToken, SessionError};
use cdrp_domain::{
    CloseReason, DeviceFingerprint, InputEvent, NormalizedPoint, Permission, PermissionSet,
};
use support::*;

const ACCEPT_ALL: ConsentDecision = ConsentDecision::Accept {
    permissions: PermissionSet::all(),
    trust_device: false,
};

fn mouse_move() -> InputEvent {
    InputEvent::MouseMove(NormalizedPoint::new(0.5, 0.5).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn password_login_streams_video_and_applies_input() {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    let (session, mut out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.expect("password login should succeed");
    assert_eq!(session.host().fingerprint, host.fingerprint);
    assert_eq!(session.monitors().len(), 1);

    wait_for(&mut out.events, |e| {
        matches!(e, ViewerEvent::Connected { .. })
    })
    .await;
    let started = wait_for(&mut host.events, |e| {
        matches!(e, HostEvent::SessionStarted(_))
    })
    .await;
    if let HostEvent::SessionStarted(info) = started {
        assert_eq!(info.viewer.fingerprint, viewer.fingerprint);
    }

    eventually(|| out.sink.frames.load(Ordering::SeqCst) >= 5).await;
    assert!(out.sink.keyframes.load(Ordering::SeqCst) >= 1);

    assert!(session.send_input(mouse_move()));
    eventually(|| !host.input.events.lock().unwrap().is_empty()).await;

    session.disconnect();
    let ended = wait_for(&mut host.events, |e| {
        matches!(e, HostEvent::SessionEnded { .. })
    })
    .await;
    assert!(matches!(
        ended,
        HostEvent::SessionEnded {
            reason: CloseReason::ViewerDisconnected,
            ..
        }
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn broken_screen_capture_ends_the_session_instead_of_showing_black() {
    let broken = FakeVideo {
        broken_capture: true,
        ..FakeVideo::default()
    };
    let mut host = start_host_with_video(broken, |_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    let (session, mut out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    session.expect("login itself works");

    let ended = wait_for(&mut host.events, |e| {
        matches!(e, HostEvent::SessionEnded { .. })
    })
    .await;
    assert!(matches!(
        ended,
        HostEvent::SessionEnded {
            reason: CloseReason::HostDisconnected,
            ..
        }
    ));
    wait_for(&mut out.events, |e| {
        matches!(e, ViewerEvent::Disconnected { .. })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_password_is_rejected_then_throttled() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    for _ in 0..3 {
        let (result, _) = connect(&viewer, request(host.address, password("wrong guess!"))).await;
        assert!(matches!(
            result,
            Err(ConnectError::Rejected {
                reason: CloseReason::AuthenticationFailed,
                ..
            })
        ));
    }
    let (result, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    match result {
        Err(ConnectError::Rejected {
            reason: CloseReason::TooManyAttempts,
            retry_after_secs,
        }) => assert!(retry_after_secs > 0),
        other => panic!("expected throttling, got {other:?}"),
    }
    assert!(!host.audit.events.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn password_login_fails_when_unattended_access_is_off() {
    let host = start_host(
        |policy| policy.unattended_password = None,
        ConsentDecision::Deny,
    );
    let viewer = new_viewer();
    let (result, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    assert!(matches!(result, Err(ConnectError::Rejected { .. })));
}

#[tokio::test(flavor = "multi_thread")]
async fn attended_consent_shows_matching_codes_and_can_enroll_device() {
    let host = start_host(
        |_| {},
        ConsentDecision::Accept {
            permissions: PermissionSet::all(),
            trust_device: true,
        },
    );
    let viewer = new_viewer();

    let (session, mut out) =
        connect(&viewer, request(host.address, ViewerCredentials::Attended)).await;
    let session = session.expect("attended login should succeed");
    let awaiting = wait_for(&mut out.events, |e| {
        matches!(e, ViewerEvent::AwaitingApproval { .. })
    })
    .await;
    let ViewerEvent::AwaitingApproval { short_auth_code } = awaiting else {
        unreachable!()
    };
    assert_eq!(host.consent.codes.lock().unwrap()[0], short_auth_code);
    assert_eq!(host.trust.list().len(), 1);
    session.disconnect();

    // Second login uses the enrolled key; no consent prompt.
    let (again, _) = connect(
        &viewer,
        request(host.address, ViewerCredentials::TrustedDevice),
    )
    .await;
    again.expect("trusted device login should succeed");
    assert_eq!(host.consent.codes.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn attended_denial_is_reported() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (result, _) = connect(&viewer, request(host.address, ViewerCredentials::Attended)).await;
    assert!(matches!(
        result,
        Err(ConnectError::Rejected {
            reason: CloseReason::ConsentDenied,
            ..
        })
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn untrusted_device_cannot_use_trusted_login() {
    let host = start_host(|_| {}, ACCEPT_ALL);
    let viewer = new_viewer();
    let (result, _) = connect(
        &viewer,
        request(host.address, ViewerCredentials::TrustedDevice),
    )
    .await;
    assert!(matches!(result, Err(ConnectError::Rejected { .. })));
}

#[tokio::test(flavor = "multi_thread")]
async fn view_only_session_cannot_send_input() {
    let host = start_host(
        |_| {},
        ConsentDecision::Accept {
            permissions: PermissionSet::view_only(),
            trust_device: false,
        },
    );
    let viewer = new_viewer();
    let (session, _) = connect(&viewer, request(host.address, ViewerCredentials::Attended)).await;
    let session = session.unwrap();
    assert!(!session.permissions().allows(Permission::ControlInput));
    assert!(!session.send_input(mouse_move()));
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(host.input.events.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn host_can_reduce_permissions_mid_session() {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (session, mut out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    let started = wait_for(&mut host.events, |e| {
        matches!(e, HostEvent::SessionStarted(_))
    })
    .await;
    let HostEvent::SessionStarted(info) = started else {
        unreachable!()
    };

    assert!(
        host.service
            .set_session_permissions(&info.session_id, PermissionSet::view_only())
    );
    wait_for(&mut out.events, |e| {
        matches!(e, ViewerEvent::PermissionsChanged { .. })
    })
    .await;
    assert!(!session.permissions().allows(Permission::ControlInput));
    assert!(!session.send_input(mouse_move()));
}

#[tokio::test(flavor = "multi_thread")]
async fn clipboard_syncs_both_ways() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (session, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let _session = session.unwrap();

    // Let both watchers record the starting (empty) clipboard first.
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;

    viewer.clipboard.write_text_for_test("from viewer");
    eventually(|| host.clipboard.text.lock().unwrap().as_deref() == Some("from viewer")).await;

    *host.clipboard.text.lock().unwrap() = Some("from host".into());
    eventually(|| viewer.clipboard.text.lock().unwrap().as_deref() == Some("from host")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn clipboard_is_not_shared_when_disabled_by_host() {
    let host = start_host(
        |policy| policy.clipboard_enabled = false,
        ConsentDecision::Deny,
    );
    let viewer = new_viewer();
    let (session, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    assert!(!session.permissions().allows(Permission::Clipboard));

    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    viewer.clipboard.write_text_for_test("secret");
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    assert!(host.clipboard.text.lock().unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn text_copied_while_viewer_sharing_is_off_is_never_sent() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (session, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;

    session.set_clipboard_sync(false);
    viewer.clipboard.write_text_for_test("copied while off");
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    session.set_clipboard_sync(true);
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    assert!(host.clipboard.text.lock().unwrap().is_none());

    viewer.clipboard.write_text_for_test("copied while on");
    eventually(|| host.clipboard.text.lock().unwrap().as_deref() == Some("copied while on")).await;
}

/// A phone tells the person about every read of the clipboard, or even asks.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_reads_the_clipboard_while_it_is_not_shared() {
    let mut host = start_host(
        |policy| policy.clipboard_enabled = false,
        ConsentDecision::Deny,
    );
    let viewer = new_viewer();
    let (session, out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    let reads = |clipboard: &MemoryClipboard| clipboard.reads.load(Ordering::SeqCst);

    // At 20 ms each, that is longer than the clipboard stays unread while it is shared.
    eventually(|| out.sink.frames.load(Ordering::SeqCst) >= 40).await;
    assert_eq!((reads(&host.clipboard), reads(&viewer.clipboard)), (0, 0));

    // The person who watches shares nothing, the host does.
    session.set_clipboard_sync(false);
    host.service.update_policy(HostPolicy {
        clipboard_enabled: true,
        ..host.service.policy()
    });
    let started = |event: &HostEvent| matches!(event, HostEvent::SessionStarted(_));
    let HostEvent::SessionStarted(info) = wait_for(&mut host.events, started).await else {
        unreachable!()
    };
    let everything = PermissionSet::all();
    assert!(
        host.service
            .set_session_permissions(&info.session_id, everything)
    );
    eventually(|| reads(&host.clipboard) >= 2).await;
    assert_eq!(reads(&viewer.clipboard), 0);

    session.set_clipboard_sync(true);
    eventually(|| reads(&viewer.clipboard) >= 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn files_upload_and_download_with_verification() {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (session, mut out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();

    let content: Vec<u8> = (0..2_000_000u32).map(|i| (i % 251) as u8).collect();
    let source = tempfile::tempdir().unwrap();
    let path = source.path().join("report.bin");
    std::fs::write(&path, &content).unwrap();

    let file = cdrp_storage::open_outgoing_file(&path).await.unwrap();
    session
        .send_file(file)
        .await
        .expect("upload should succeed");
    let received = host.downloads.path().join("report.bin");
    assert_eq!(std::fs::read(&received).unwrap(), content);
    wait_for(
        &mut host.events,
        |e| matches!(e, HostEvent::Transfer(update) if update.state == TransferState::Completed),
    )
    .await;

    let session_id = host.service.sessions().remove(0).session_id;
    let back = cdrp_storage::open_outgoing_file(&received).await.unwrap();
    host.service
        .send_file(&session_id, back)
        .await
        .expect("download should succeed");
    wait_for(
        &mut out.events,
        |e| matches!(e, ViewerEvent::Transfer(update) if update.state == TransferState::Completed),
    )
    .await;
    assert_eq!(
        std::fs::read(viewer.downloads.path().join("report.bin")).unwrap(),
        content
    );
}

/// A file that never ends, so that a test can stop it in the middle.
fn endless_file() -> OutgoingFile {
    OutgoingFile {
        name: "film.mkv".to_owned(),
        size: 8 * 1024 * 1024 * 1024,
        reader: Box::new(tokio::io::repeat(7)),
    }
}

fn host_transfer(event: &HostEvent, state: TransferState) -> bool {
    matches!(event, HostEvent::Transfer(update) if update.state == state)
}

fn viewer_transfer(event: &ViewerEvent, state: TransferState) -> bool {
    matches!(event, ViewerEvent::Transfer(update) if update.state == state)
}

#[derive(Clone, Copy)]
enum StoppedBy {
    Host,
    Viewer,
    /// The host takes the right to exchange files away from this viewer.
    TakingTheRight,
    /// The host switches files off for everybody.
    TheSetting,
}

/// A file can be stopped in the middle, whoever sends it. Both ends are told, no half file stays,
/// and the session goes on.
async fn stop_a_file(host_sends: bool, stopped_by: StoppedBy) {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (session, mut out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    let session_id = host.service.sessions().remove(0).session_id;

    let sending = {
        let (service, session) = (host.service.clone(), session.clone());
        tokio::spawn(async move {
            if host_sends {
                service.send_file(&session_id, endless_file()).await
            } else {
                session.send_file(endless_file()).await
            }
        })
    };
    // Data is really moving at both ends.
    let moving = |update: &TransferUpdate| update.bytes_done > 0;
    let at_host = wait_for(
        &mut host.events,
        |e| matches!(e, HostEvent::Transfer(update) if moving(update)),
    )
    .await;
    let at_viewer = wait_for(
        &mut out.events,
        |e| matches!(e, ViewerEvent::Transfer(update) if moving(update)),
    )
    .await;
    let (HostEvent::Transfer(at_host), ViewerEvent::Transfer(at_viewer)) = (at_host, at_viewer)
    else {
        unreachable!()
    };

    match stopped_by {
        StoppedBy::Host => assert!(host.service.stop_transfer(&at_host.transfer_id)),
        StoppedBy::Viewer => assert!(session.stop_transfer(&at_viewer.transfer_id)),
        StoppedBy::TakingTheRight => {
            let no_files = PermissionSet::all().without(Permission::FileTransfer);
            assert!(host.service.set_session_permissions(&session_id, no_files));
        }
        StoppedBy::TheSetting => host.service.update_policy(HostPolicy {
            file_transfer_enabled: false,
            ..host.service.policy()
        }),
    }

    let sent = tokio::time::timeout(Duration::from_secs(10), sending).await;
    assert!(matches!(
        sent.unwrap().unwrap(),
        Err(SessionError::TransferStopped)
    ));
    wait_for(&mut host.events, |e| {
        host_transfer(e, TransferState::Stopped)
    })
    .await;
    wait_for(&mut out.events, |e| {
        viewer_transfer(e, TransferState::Stopped)
    })
    .await;
    for folder in [host.downloads.path(), viewer.downloads.path()] {
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);
    }
    assert!(!host.service.stop_transfer(&at_host.transfer_id));
    assert!(session.is_active());
    assert_eq!(host.service.sessions().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_viewer_stops_a_file_it_sends() {
    stop_a_file(false, StoppedBy::Viewer).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_stops_a_file_it_receives() {
    stop_a_file(false, StoppedBy::Host).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_stops_a_file_it_sends() {
    stop_a_file(true, StoppedBy::Host).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_viewer_stops_a_file_it_receives() {
    stop_a_file(true, StoppedBy::Viewer).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_the_right_away_stops_a_file_the_host_receives() {
    stop_a_file(false, StoppedBy::TakingTheRight).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_the_right_away_stops_a_file_the_host_sends() {
    stop_a_file(true, StoppedBy::TakingTheRight).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_files_off_stops_a_file_the_host_receives() {
    stop_a_file(false, StoppedBy::TheSetting).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_files_off_stops_a_file_the_host_sends() {
    stop_a_file(true, StoppedBy::TheSetting).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn upload_is_refused_without_file_permission() {
    let host = start_host(
        |policy| policy.file_transfer_enabled = false,
        ConsentDecision::Deny,
    );
    let viewer = new_viewer();
    let (session, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    assert!(!session.permissions().allows(Permission::FileTransfer));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.txt");
    std::fs::write(&path, b"data").unwrap();
    let file = cdrp_storage::open_outgoing_file(&path).await.unwrap();
    assert!(session.send_file(file).await.is_err());
    assert_eq!(std::fs::read_dir(host.downloads.path()).unwrap().count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn revoking_a_device_ends_its_session_and_blocks_future_logins() {
    let host = start_host(
        |_| {},
        ConsentDecision::Accept {
            permissions: PermissionSet::all(),
            trust_device: true,
        },
    );
    let viewer = new_viewer();
    let (session, _) = connect(&viewer, request(host.address, ViewerCredentials::Attended)).await;
    session.unwrap();
    *host.consent.decision.lock().unwrap() = ConsentDecision::Deny;

    let (trusted, mut out) = connect(
        &viewer,
        request(host.address, ViewerCredentials::TrustedDevice),
    )
    .await;
    let trusted = trusted.unwrap();
    assert!(host.service.revoke_device(&viewer.fingerprint).unwrap());
    let event = wait_for(&mut out.events, |e| {
        matches!(e, ViewerEvent::Disconnected { .. })
    })
    .await;
    assert!(matches!(
        event,
        ViewerEvent::Disconnected {
            reason: CloseReason::DeviceRevoked
        }
    ));
    assert!(!trusted.is_active());

    let (again, _) = connect(
        &viewer,
        request(host.address, ViewerCredentials::TrustedDevice),
    )
    .await;
    assert!(again.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_a_device_ends_its_session_also_when_that_cannot_be_saved() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    host.trust.trust(&viewer);
    let (session, mut out) = connect(
        &viewer,
        request(host.address, ViewerCredentials::TrustedDevice),
    )
    .await;
    let _session = session.unwrap();

    host.trust.disk_is_full.store(true, Ordering::SeqCst);
    assert!(host.service.revoke_device(&viewer.fingerprint).is_err());

    wait_for(&mut out.events, |event| {
        matches!(event, ViewerEvent::Disconnected { .. })
    })
    .await;
    eventually(|| host.service.sessions().is_empty()).await;
    let events = host.audit.events.lock().unwrap();
    let removed = |event: &AuditEvent| matches!(event, AuditEvent::DeviceRevoked { .. });
    assert!(!events.iter().any(removed), "it is still trusted");
}

#[tokio::test(flavor = "multi_thread")]
async fn pinned_host_identity_mismatch_aborts() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let mut pinned = request(host.address, password(PASSWORD));
    pinned.expected_host = Some(DeviceFingerprint::from_bytes([9; 32]));
    let (result, _) = connect(&viewer, pinned).await;
    assert!(matches!(
        result,
        Err(ConnectError::HostIdentityChanged { .. })
    ));

    let mut correct = request(host.address, password(PASSWORD));
    correct.expected_host = Some(host.fingerprint);
    let (result, _) = connect(&viewer, correct).await;
    assert!(result.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn host_can_end_all_sessions() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let (session, mut out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    session.unwrap();
    eventually(|| host.service.sessions().len() == 1).await;
    host.service.end_all_sessions();
    let event = wait_for(&mut out.events, |e| {
        matches!(e, ViewerEvent::Disconnected { .. })
    })
    .await;
    assert!(matches!(
        event,
        ViewerEvent::Disconnected {
            reason: CloseReason::HostDisconnected
        }
    ));
    eventually(|| host.service.sessions().is_empty()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn second_consent_request_is_declined_while_one_is_open() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    *host.consent.delay.lock().unwrap() = Duration::from_secs(2);
    let first_viewer = new_viewer();
    let second_viewer = new_viewer();

    let first = connect(
        &first_viewer,
        request(host.address, ViewerCredentials::Attended),
    );
    let second = async {
        eventually(|| host.consent.codes.lock().unwrap().len() == 1).await;
        connect(
            &second_viewer,
            request(host.address, ViewerCredentials::Attended),
        )
        .await
    };
    let ((first, _), (second, _)) = tokio::join!(first, second);

    for result in [first, second] {
        assert!(matches!(
            result,
            Err(ConnectError::Rejected {
                reason: CloseReason::ConsentDenied,
                ..
            })
        ));
    }
    assert_eq!(host.consent.codes.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_while_the_host_is_asked_closes_its_prompt() {
    let host = start_host(|_| {}, ACCEPT_ALL);
    *host.consent.delay.lock().unwrap() = Duration::from_secs(5);
    let viewer = new_viewer();
    let cancel = CancellationToken::new();

    let connecting = connect_until(
        &viewer,
        request(host.address, ViewerCredentials::Attended),
        &cancel,
    );
    let press_cancel = async {
        eventually(|| host.consent.codes.lock().unwrap().len() == 1).await;
        cancel.cancel();
    };
    let ((result, _), ()) = tokio::join!(connecting, press_cancel);

    assert!(matches!(result, Err(ConnectError::Cancelled)));
    eventually(|| !host.consent.dismissed.lock().unwrap().is_empty()).await;
    // The very request that was asked is the one taken off the screen.
    assert_eq!(
        *host.consent.dismissed.lock().unwrap(),
        *host.consent.asked.lock().unwrap()
    );
    assert!(host.service.sessions().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_while_the_host_chooses_a_screen_stops_the_question() {
    let video = FakeVideo {
        ask_which_screen: true,
        ..FakeVideo::default()
    };
    let opening = Arc::clone(&video.opening);
    let mut host = start_host_with_video(video, |_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    let cancel = CancellationToken::new();

    let connecting = connect_until(&viewer, request(host.address, password(PASSWORD)), &cancel);
    let press_cancel = async {
        eventually(|| opening.asked.load(Ordering::SeqCst)).await;
        cancel.cancel();
    };
    let ((result, _), ()) = tokio::join!(connecting, press_cancel);

    assert!(matches!(result, Err(ConnectError::Cancelled)));
    eventually(|| opening.cancelled.load(Ordering::SeqCst)).await;
    assert!(host.service.sessions().is_empty());
    // The session never started, so nobody was told that it had.
    assert!(host.events.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn host_refusing_to_share_the_screen_reads_as_declined() {
    let video = FakeVideo {
        refuse_sharing: true,
        ..FakeVideo::default()
    };
    let mut host = start_host_with_video(video, |_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    let (result, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;

    assert!(matches!(
        result,
        Err(ConnectError::Rejected {
            reason: CloseReason::ConsentDenied,
            ..
        })
    ));
    assert!(host.events.try_recv().is_err());
    // The viewer did sign in: the activity log says so.
    assert!(
        host.audit
            .events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(
                event,
                AuditEvent::ScreenNotShared {
                    reason: CloseReason::ConsentDenied,
                    ..
                }
            ))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_without_a_screen_says_so_in_plain_words() {
    let video = FakeVideo {
        no_screen: true,
        ..FakeVideo::default()
    };
    let host = start_host_with_video(video, |_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();

    let (result, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;

    let Err(error) = result else {
        panic!("a host without a screen must refuse the session");
    };
    assert!(matches!(
        error,
        ConnectError::Rejected {
            reason: CloseReason::ScreenUnavailable,
            ..
        }
    ));
    assert_eq!(
        error.to_string(),
        "The other device could not share its screen."
    );
}
