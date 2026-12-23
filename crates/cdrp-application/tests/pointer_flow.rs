//! Hiding the mouse pointer of the host in what one viewer sees.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use cdrp_application::ports::{ConsentDecision, HostEvent};
use cdrp_application::viewer::{ViewerCredentials, ViewerSession};
use cdrp_domain::{PermissionSet, SessionId};
use support::*;

/// Long enough for a message that must not come.
const A_MOMENT: Duration = Duration::from_millis(300);

fn host_with_a_pointer(permissions: PermissionSet) -> (Host, Arc<Pointers>) {
    let pointers = Arc::new(Pointers::default());
    let video = FakeVideo {
        pointers: Some(Arc::clone(&pointers)),
        ..FakeVideo::default()
    };
    let yes = ConsentDecision::Accept {
        permissions,
        trust_device: false,
    };
    (start_host_with_video(video, |_| {}, yes), pointers)
}

async fn visit(host: &mut Host) -> (ViewerSession, SessionId) {
    let asking = request(host.address, ViewerCredentials::Attended);
    let (session, _) = connect(&new_viewer(), asking).await;
    let started = |event: &HostEvent| matches!(event, HostEvent::SessionStarted(_));
    let HostEvent::SessionStarted(info) = wait_for(&mut host.events, started).await else {
        unreachable!()
    };
    (session.unwrap(), info.session_id)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_viewer_hides_the_pointer_of_the_host_and_shows_it_again() {
    let (mut host, pointers) = host_with_a_pointer(PermissionSet::all());
    let (session, _) = visit(&mut host).await;
    assert!(session.can_hide_pointer());
    assert_eq!(pointers.shown(), [true]);

    session.show_pointer(false);
    eventually(|| pointers.shown() == [false]).await;
    session.show_pointer(true);
    eventually(|| pointers.shown() == [true]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_of_several_quick_choices_counts() {
    let (mut host, pointers) = host_with_a_pointer(PermissionSet::all());
    let (session, _) = visit(&mut host).await;
    for round in 0..1_001 {
        session.show_pointer(round % 2 == 1);
    }
    eventually(|| pointers.shown() == [false]).await;
    tokio::time::sleep(A_MOMENT).await;
    assert_eq!(pointers.shown(), [false]);
    assert!(session.is_active());
}

#[tokio::test(flavor = "multi_thread")]
async fn each_viewer_chooses_alone() {
    let (mut host, pointers) = host_with_a_pointer(PermissionSet::all());
    let (first, _) = visit(&mut host).await;
    let (_second, _) = visit(&mut host).await;
    first.show_pointer(false);
    eventually(|| pointers.shown() == [false, true]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn who_only_watches_always_sees_the_pointer() {
    let (mut host, pointers) = host_with_a_pointer(PermissionSet::view_only());
    let (session, _) = visit(&mut host).await;
    session.show_pointer(false);
    tokio::time::sleep(A_MOMENT).await;
    assert_eq!(pointers.changes.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_pointer_comes_back_when_the_right_to_control_is_taken_away() {
    let (mut host, pointers) = host_with_a_pointer(PermissionSet::all());
    let (session, id) = visit(&mut host).await;
    session.show_pointer(false);
    eventually(|| pointers.shown() == [false]).await;

    let allow = |rights| assert!(host.service.set_session_permissions(&id, rights));
    allow(PermissionSet::view_only());
    eventually(|| pointers.shown() == [true]).await;
    allow(PermissionSet::all());
    eventually(|| pointers.shown() == [false]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pointer_that_cannot_be_hidden_stays_and_the_session_goes_on() {
    let (mut host, pointers) = host_with_a_pointer(PermissionSet::all());
    let (session, _) = visit(&mut host).await;
    pointers.stuck.store(true, Ordering::SeqCst);
    session.show_pointer(false);
    tokio::time::sleep(A_MOMENT).await;
    assert_eq!(pointers.shown(), [true]);
    assert!(session.is_active());

    pointers.stuck.store(false, Ordering::SeqCst);
    session.show_pointer(true);
    eventually(|| pointers.changes.load(Ordering::SeqCst) == 1).await;
    session.show_pointer(false);
    eventually(|| pointers.shown() == [false]).await;
}
