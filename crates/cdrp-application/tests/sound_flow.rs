//! The sound of the host reaches the viewer, but only while both sides want it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::atomic::Ordering;

use cdrp_application::host::HostPolicy;
use cdrp_application::ports::{AuditEvent, ConsentDecision, HostEvent, ViewerEvent};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{Permission, PermissionSet, SessionId, SoundProblem};
use support::*;

/// Someone who came in with the password, and hears the host.
struct Visit {
    host: Host,
    viewer: Viewer,
    session: ViewerSession,
    out: Outputs,
    id: SessionId,
}

impl Visit {
    async fn start() -> Self {
        let mut host = start_host(|_| {}, ConsentDecision::Deny);
        let viewer = new_viewer();
        let (session, out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
        let started = |event: &HostEvent| matches!(event, HostEvent::SessionStarted(_));
        let HostEvent::SessionStarted(info) = wait_for(&mut host.events, started).await else {
            unreachable!()
        };
        viewer.loudspeaker.hears_more().await;
        Self {
            id: info.session_id,
            session: session.unwrap(),
            host,
            viewer,
            out,
        }
    }

    fn may_hear(&self, may: bool) {
        let mut permissions = PermissionSet::usual();
        if !may {
            permissions = permissions.without(Permission::Sound);
        }
        let changed = self
            .host
            .service
            .set_session_permissions(&self.id, permissions);
        assert!(changed);
    }

    async fn is_told(&mut self, expected: Option<SoundProblem>) {
        let is_it = |event: &ViewerEvent| matches!(event, ViewerEvent::SoundChanged { problem } if *problem == expected);
        wait_for(&mut self.out.events, is_it).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_viewer_hears_the_host_until_it_switches_that_off() {
    let visit = Visit::start().await;
    let is_recorded = || visit.host.music.is_recorded.load(Ordering::SeqCst);
    let is_open = || visit.viewer.loudspeaker.is_open.load(Ordering::SeqCst);

    visit.session.set_sound(false);
    eventually(|| !is_open()).await;
    eventually(|| !is_recorded()).await;
    visit.viewer.loudspeaker.stays_silent().await;

    visit.session.set_sound(true);
    visit.viewer.loudspeaker.hears_more().await;

    visit.session.disconnect();
    eventually(|| !is_open() && !is_recorded()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_off_and_on_many_times_ends_as_it_was_left() {
    let visit = Visit::start().await;
    for _ in 0..20 {
        visit.session.set_sound(false);
        tokio::task::yield_now().await;
        visit.session.set_sound(true);
        tokio::task::yield_now().await;
    }
    visit.viewer.loudspeaker.hears_more().await;
    for on in [false, true].repeat(20) {
        visit.session.set_sound(on);
        tokio::time::sleep(std::time::Duration::from_millis(7)).await;
    }
    visit.viewer.loudspeaker.hears_more().await;
    visit.session.set_sound(false);
    eventually(|| !visit.host.music.is_recorded.load(Ordering::SeqCst)).await;
    visit.viewer.loudspeaker.stays_silent().await;
    assert!(visit.session.is_active());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_can_take_the_right_to_hear_and_give_it_back() {
    let visit = Visit::start().await;
    visit.may_hear(false);
    eventually(|| !visit.host.music.is_recorded.load(Ordering::SeqCst)).await;
    visit.viewer.loudspeaker.stays_silent().await;
    visit.may_hear(true);
    visit.viewer.loudspeaker.hears_more().await;

    let changes: Vec<bool> = visit
        .host
        .audit
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            AuditEvent::PermissionsChanged {
                session_id,
                permissions,
                ..
            } if *session_id == visit.id => Some(permissions.allows(Permission::Sound)),
            _ => None,
        })
        .collect();
    assert_eq!(changes, [false, true]);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_hears_a_host_that_does_not_share_its_sound() {
    let visit = Visit::start().await;
    visit.host.service.update_policy(HostPolicy {
        sound_enabled: false,
        ..visit.host.service.policy()
    });
    eventually(|| !visit.host.music.is_recorded.load(Ordering::SeqCst)).await;
    visit.viewer.loudspeaker.stays_silent().await;
    let may = visit.host.service.sessions()[0].permissions;
    assert!(!may.allows(Permission::Sound) && may.allows(Permission::ControlInput));

    visit.may_hear(true);
    visit.viewer.loudspeaker.stays_silent().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_viewers_share_one_recording() {
    let first = Visit::start().await;
    let second = new_viewer();
    let request = request(first.host.address, password(PASSWORD));
    let (session, _out) = connect(&second, request).await;
    second.loudspeaker.hears_more().await;
    first.viewer.loudspeaker.hears_more().await;
    assert_eq!(first.host.music.recordings.load(Ordering::SeqCst), 1);

    first.session.set_sound(false);
    second.loudspeaker.hears_more().await;
    first.viewer.loudspeaker.stays_silent().await;
    session.unwrap().disconnect();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_viewer_learns_that_the_host_has_no_output() {
    let mut visit = Visit::start().await;
    visit.host.music.no_output.store(true, Ordering::SeqCst);
    visit.is_told(Some(SoundProblem::NoOutput)).await;

    // While it is off there is nothing to say about it, and after that the same is still true.
    visit.session.set_sound(false);
    visit.is_told(None).await;
    visit.session.set_sound(true);
    visit.is_told(Some(SoundProblem::NoOutput)).await;

    visit.host.music.no_output.store(false, Ordering::SeqCst);
    visit.is_told(None).await;
    visit.viewer.loudspeaker.hears_more().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_long_silence_the_next_sound_is_heard() {
    let visit = Visit::start().await;
    let is_open = || visit.viewer.loudspeaker.is_open.load(Ordering::SeqCst);
    visit.host.music.is_paused.store(true, Ordering::SeqCst);
    // The loudspeaker is given back to other apps meanwhile.
    eventually(|| !is_open()).await;
    visit.host.music.is_paused.store(false, Ordering::SeqCst);
    visit.viewer.loudspeaker.hears_more().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sound_that_cannot_be_played_does_not_harm_the_session() {
    let host = start_host(|_| {}, ConsentDecision::Deny);
    let viewer = new_viewer();
    viewer.loudspeaker.is_broken.store(true, Ordering::SeqCst);
    let (session, out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
    let session = session.unwrap();
    viewer.loudspeaker.stays_silent().await;
    let frames = || out.sink.frames.load(Ordering::SeqCst);
    let before = frames();
    eventually(|| frames() > before).await;
    assert!(session.is_active());

    // It is tried again by itself, for example after headphones were plugged in.
    viewer.loudspeaker.is_broken.store(false, Ordering::SeqCst);
    viewer.loudspeaker.hears_more().await;
}

/// The host sends more slowly than this device plays.
#[tokio::test(flavor = "multi_thread")]
async fn a_network_that_is_too_slow_carries_no_sound_for_a_while() {
    let mut visit = Visit::start().await;
    visit.host.music.is_slow.store(true, Ordering::SeqCst);
    visit.is_told(Some(SoundProblem::SlowNetwork)).await;
    let is_recorded = || visit.host.music.is_recorded.load(Ordering::SeqCst);
    eventually(|| !is_recorded()).await;
    visit.viewer.loudspeaker.stays_silent().await;

    // The next try is a minute later, but this starts anew.
    visit.host.music.is_slow.store(false, Ordering::SeqCst);
    visit.session.set_sound(false);
    visit.is_told(None).await;
    visit.session.set_sound(true);
    visit.viewer.loudspeaker.hears_more().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_and_a_host_from_before_sound_still_work() {
    let new_host = start_host(|_| {}, ConsentDecision::Deny);
    let old_host = start_host_without_sound();
    for (host, viewer) in [
        (&new_host, viewer_with_sound(false)),
        (&old_host, new_viewer()),
    ] {
        let (session, out) = connect(&viewer, request(host.address, password(PASSWORD))).await;
        let session = session.unwrap();
        let permissions = session.permissions();
        assert!(!permissions.allows(Permission::Sound));
        assert!(permissions.allows(Permission::ControlInput));
        session.set_sound(true);
        viewer.loudspeaker.stays_silent().await;
        assert_eq!(host.music.recordings.load(Ordering::SeqCst), 0);
        assert!(session.is_active() && out.sink.frames.load(Ordering::SeqCst) > 0);

        // Nobody can give more than the app at the other end knows.
        let id = host.service.sessions()[0].session_id;
        let everything = PermissionSet::all();
        assert!(host.service.set_session_permissions(&id, everything));
        assert!(
            !host.service.sessions()[0]
                .permissions
                .allows(Permission::Sound)
        );
    }
}
