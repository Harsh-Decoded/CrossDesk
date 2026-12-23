//! What a host tells about its ways in, and what counts there as a failed try.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use cdrp_application::ports::{AuditEvent, ConsentDecision, ViewerEvent};
use cdrp_application::viewer::{ConnectError, ViewerCredentials};
use cdrp_domain::CloseReason;
use support::*;

/// More tries than a wrong password has.
const MANY_TRIES: usize = 5;

fn only_with_a_password() -> Host {
    start_host(
        |policy| policy.allow_attended = false,
        ConsentDecision::Deny,
    )
}

fn only_by_asking() -> Host {
    start_host(
        |policy| policy.unattended_password = None,
        ConsentDecision::Deny,
    )
}

fn failed_tries_in_the_log(host: &Host) -> usize {
    let events = host.audit.events.lock().unwrap();
    events
        .iter()
        .filter(|event| matches!(event, AuditEvent::AuthenticationFailed { .. }))
        .count()
}

/// The question that the viewer was told about, if any: does that host have a password?
fn asked_and_has_password(out: &mut Outputs) -> Option<bool> {
    while let Ok(event) = out.events.try_recv() {
        if let ViewerEvent::AwaitingApproval { has_password, .. } = event {
            return Some(has_password);
        }
    }
    None
}

/// The apps come without a password first, and ask for it when the host says that it needs one.
#[tokio::test(flavor = "multi_thread")]
async fn coming_without_the_password_first_is_no_failed_try() {
    let host = only_with_a_password();
    let viewer = new_viewer();
    for _ in 0..MANY_TRIES {
        let (result, mut out) =
            connect(&viewer, request(host.address, ViewerCredentials::Attended)).await;
        assert_eq!(refusal(result), CloseReason::AuthenticationFailed);
        assert_eq!(asked_and_has_password(&mut out), None, "nobody is asked");
    }
    let (session, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    session.expect("the right password must still be taken");
    assert_eq!(failed_tries_in_the_log(&host), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_for_a_host_without_one_is_no_wrong_password() {
    let host = only_by_asking();
    let viewer = new_viewer();
    for _ in 0..MANY_TRIES {
        let (result, _) = connect(&viewer, request(host.address, password(PASSWORD))).await;
        assert!(matches!(result, Err(ConnectError::NoPassword)));
    }
    assert_eq!(failed_tries_in_the_log(&host), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_without_any_way_in_says_so() {
    let host = start_host(
        |policy| {
            policy.unattended_password = None;
            policy.allow_attended = false;
        },
        ConsentDecision::Deny,
    );
    for credentials in [ViewerCredentials::Attended, password(PASSWORD)] {
        let (result, _) = connect(&new_viewer(), request(host.address, credentials)).await;
        assert!(matches!(result, Err(ConnectError::NoWayIn)));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_waits_for_an_answer_knows_whether_there_is_a_password() {
    let with_both = start_host(|_| {}, ConsentDecision::Deny);
    for (host, has_password) in [(only_by_asking(), false), (with_both, true)] {
        let asking = request(host.address, ViewerCredentials::Attended);
        let (result, mut out) = connect(&new_viewer(), asking).await;
        assert_eq!(refusal(result), CloseReason::ConsentDenied);
        assert_eq!(asked_and_has_password(&mut out), Some(has_password));
    }
}
