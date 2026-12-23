//! Viewers who wait to be let in, while something changes at the host.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use cdrp_application::host::HostPolicy;
use cdrp_application::ports::{ConsentDecision, HostEvent};
use cdrp_application::viewer::{ConnectError, ViewerCredentials};
use cdrp_domain::{CloseReason, Permission, PermissionSet};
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

/// Asks to connect, does something at the host while the question is open, and tells how it ended.
async fn ask_and_meanwhile(host: &Host, change: impl Fn()) -> CloseReason {
    let viewer = new_viewer();
    let connecting = connect(&viewer, request(host.address, ViewerCredentials::Attended));
    let meanwhile = async {
        eventually(|| !host.consent.asked.lock().unwrap().is_empty()).await;
        change();
    };
    let ((result, _), ()) = tokio::join!(connecting, meanwhile);
    let Err(ConnectError::Rejected { reason, .. }) = result else {
        panic!("let in, or not told why: {result:?}");
    };
    reason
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
