//! Keys and mouse buttons that are down when a person loses control. Nobody else can let go of
//! them, so the host must.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use cdrp_application::ports::{ConsentDecision, HostEvent, Listener};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{InputEvent, KeyCode, MouseButton, Permission, PermissionSet, SessionId};
use support::*;

const SHIFT: u32 = 42;
const KEY_A: u32 = 30;

fn key(code: u32, pressed: bool) -> InputEvent {
    let code = KeyCode::new(code).unwrap();
    InputEvent::Key { code, pressed }
}

fn left_button(pressed: bool) -> InputEvent {
    let button = MouseButton::Left;
    InputEvent::MouseButton { button, pressed }
}

fn injected(host: &Host) -> Vec<InputEvent> {
    host.input.events.lock().unwrap().clone()
}

/// A person who controls the host, and the ID of that session at the host.
async fn controller(host: &mut Host) -> (ViewerSession, SessionId, Viewer) {
    let viewer = new_viewer();
    let (session, _out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let started = |event: &HostEvent| matches!(event, HostEvent::SessionStarted(_));
    let HostEvent::SessionStarted(info) = wait_for(&mut host.events, started).await else {
        unreachable!()
    };
    (session.unwrap(), info.session_id, viewer)
}

/// Sends the events and waits until the host has them.
async fn press(host: &Host, session: &ViewerSession, events: &[InputEvent]) {
    let before = injected(host).len();
    for event in events {
        assert!(session.send_input(event.clone()));
    }
    eventually(|| injected(host).len() == before + events.len()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_control_away_lets_go_of_what_is_down() {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let (session, id, _viewer) = controller(&mut host).await;
    press(&host, &session, &[key(SHIFT, true), left_button(true)]).await;
    press(&host, &session, &[key(KEY_A, true), key(KEY_A, false)]).await;

    let watch_only = PermissionSet::all().without(Permission::ControlInput);
    assert!(host.service.set_session_permissions(&id, watch_only));

    let let_go = [left_button(false), key(SHIFT, false)];
    eventually(|| injected(&host).ends_with(&let_go)).await;

    // Control that is given back works as before.
    assert!(
        host.service
            .set_session_permissions(&id, PermissionSet::all())
    );
    eventually(|| session.permissions().allows(Permission::ControlInput)).await;
    press(&host, &session, &[key(KEY_A, true), key(KEY_A, false)]).await;
}

#[derive(Clone, Copy)]
enum End {
    ByTheViewer,
    ByTheHost,
    ConnectionLost,
}

async fn end_with_keys_down(end: End) {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let (session, id, _viewer) = controller(&mut host).await;
    press(&host, &session, &[key(SHIFT, true), left_button(true)]).await;

    match end {
        End::ByTheViewer => session.disconnect(),
        End::ByTheHost => assert!(host.service.end_session(&id)),
        End::ConnectionLost => host.listener.shutdown().await,
    }

    let let_go = [left_button(false), key(SHIFT, false)];
    eventually(|| injected(&host).ends_with(&let_go)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_that_leaves_lets_go_of_what_is_down() {
    end_with_keys_down(End::ByTheViewer).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_ended_by_the_host_lets_go_of_what_is_down() {
    end_with_keys_down(End::ByTheHost).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_lets_go_of_what_is_down() {
    end_with_keys_down(End::ConnectionLost).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_ends_leaves_the_keys_of_others_alone() {
    let mut host = start_host(|_| {}, ConsentDecision::Deny);
    let (first, first_id, _viewer) = controller(&mut host).await;
    let (second, _, _other_viewer) = controller(&mut host).await;
    press(&host, &first, &[key(SHIFT, true)]).await;
    press(&host, &second, &[key(KEY_A, true)]).await;

    assert!(host.service.end_session(&first_id));

    eventually(|| injected(&host).ends_with(&[key(SHIFT, false)])).await;
    // The second person still controls the computer, and lets go of their own key.
    press(&host, &second, &[key(KEY_A, false)]).await;
    assert!(injected(&host).ends_with(&[key(SHIFT, false), key(KEY_A, false)]));
}
