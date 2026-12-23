//! Signing in takes a while. Whoever loses the right to come in meanwhile stays out.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use cdrp_application::host::HostPolicy;
use cdrp_application::ports::{
    ByteReceiver, ByteSender, ConsentDecision, Dialer, HostEvent, PeerConnection,
};
use cdrp_application::viewer::{ConnectError, ViewerCredentials, ViewerSession};
use cdrp_domain::{CloseReason, PROTOCOL_VERSION};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use cdrp_security::{
    Argon2Settings, DeviceIdentity, PakeRole, PakeSession, PasswordVerifier, derive_pake_secret,
};
use cdrp_transport::QuicDialer;
use support::*;

/// A host whose person chooses the screen for every viewer, as on Wayland.
fn host_that_asks_which_screen() -> (Host, Arc<OpeningWatch>) {
    let video = FakeVideo {
        ask_which_screen: true,
        ..FakeVideo::default()
    };
    let opening = Arc::clone(&video.opening);
    let host = start_host_with_video(video, |_| {}, ConsentDecision::Deny);
    (host, opening)
}

/// Signs in, and changes something at the host while the screen is being chosen there.
async fn sign_in_and_meanwhile(
    (host, opening): (&Host, &OpeningWatch),
    viewer: &Viewer,
    credentials: ViewerCredentials,
    change: impl FnOnce(),
) -> Result<ViewerSession, ConnectError> {
    let choosing = async {
        eventually(|| opening.asked.load(Ordering::SeqCst) > 0).await;
        change();
        opening.chosen.store(true, Ordering::SeqCst);
    };
    let signing_in = connect(viewer, request(host.address, credentials));
    let ((result, _), ()) = tokio::join!(signing_in, choosing);
    result
}

fn set_password(host: &Host, password: Option<PasswordVerifier>) {
    host.service.update_policy(HostPolicy {
        unattended_password: password.map(Arc::new),
        ..host.service.policy()
    });
}

fn assert_nobody_was_announced(host: &mut Host) {
    assert!(host.service.sessions().is_empty());
    while let Ok(event) = host.events.try_recv() {
        assert!(!matches!(event, HostEvent::SessionStarted(_)), "{event:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_is_removed_while_the_screen_is_chosen_stays_out() {
    let (mut host, opening) = host_that_asks_which_screen();
    let viewer = new_viewer();
    host.trust.trust(&viewer);

    let result = sign_in_and_meanwhile(
        (&host, &opening),
        &viewer,
        ViewerCredentials::TrustedDevice,
        || assert!(host.service.revoke_device(&viewer.fingerprint).unwrap()),
    )
    .await;

    assert_eq!(refusal(result), CloseReason::DeviceRevoked);
    assert_nobody_was_announced(&mut host);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_old_password_does_not_count_after_the_screen_was_chosen() {
    let another = PasswordVerifier::create("another long password").unwrap();
    for new_password in [None, Some(another)] {
        let (mut host, opening) = host_that_asks_which_screen();
        let result =
            sign_in_and_meanwhile((&host, &opening), &new_viewer(), password(PASSWORD), || {
                set_password(&host, new_password)
            })
            .await;

        assert_eq!(refusal(result), CloseReason::AuthenticationFailed);
        assert_nobody_was_announced(&mut host);
    }
}

/// Every change of a setting reads the settings file again, the same password with it.
#[tokio::test(flavor = "multi_thread")]
async fn the_same_password_read_again_still_counts() {
    let (host, opening) = host_that_asks_which_screen();
    let read_again = || {
        let current = host.service.policy().unattended_password.unwrap();
        PasswordVerifier::clone(&current)
    };
    let result =
        sign_in_and_meanwhile((&host, &opening), &new_viewer(), password(PASSWORD), || {
            set_password(&host, Some(read_again()))
        })
        .await;
    result.expect("nothing changed for this viewer");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_place_is_given_only_once() {
    let (host, opening) = host_that_asks_which_screen();
    let choosing = async {
        // Nobody has a session yet, so all of them come as far as the choice.
        eventually(|| opening.asked.load(Ordering::SeqCst) == 5).await;
        opening.chosen.store(true, Ordering::SeqCst);
    };
    let viewers: [Viewer; 5] = std::array::from_fn(|_| new_viewer());
    let come = |viewer| connect(viewer, request(host.address, password(PASSWORD)));
    let [a, b, c, d, e] = &viewers;
    let (a, b, c, d, e, ()) = tokio::join!(come(a), come(b), come(c), come(d), come(e), choosing);

    let (inside, outside): (Vec<_>, Vec<_>) = [a, b, c, d, e]
        .into_iter()
        .partition(|(result, _)| result.is_ok());
    assert_eq!(inside.len(), 4);
    for (result, _) in outside {
        assert_eq!(refusal(result), CloseReason::Busy);
    }
}

/// A viewer that signs in step by step, so that something can happen between two steps.
struct SlowViewer {
    connection: Arc<dyn PeerConnection>,
    send: ByteSender,
    recv: ByteReceiver,
}

impl SlowViewer {
    async fn dial(host: &Host) -> Self {
        let identity = DeviceIdentity::generate().unwrap();
        let dialer = QuicDialer::new(&identity).unwrap();
        let connection = dialer.dial(host.address).await.unwrap();
        let control = connection.open_bidirectional(StreamKind::Control).await;
        let (send, recv) = control.unwrap();
        Self {
            connection,
            send,
            recv,
        }
    }

    async fn say(&mut self, body: Body) {
        let message = pb::ControlMessage { body: Some(body) };
        let max = StreamKind::Control.max_message_bytes();
        write_message(&mut self.send, &message, max).await.unwrap();
    }

    async fn hear(&mut self) -> Body {
        let max = StreamKind::Control.max_message_bytes();
        let message: Option<pb::ControlMessage> = read_message(&mut self.recv, max).await.unwrap();
        message.unwrap().body.unwrap()
    }

    /// Returns what the host needs to check a password.
    async fn say_hello(&mut self) -> Argon2Settings {
        self.say(Body::Hello(pb::Hello {
            protocol_version: PROTOCOL_VERSION,
            auth_method: pb::AuthMethod::Password.into(),
            ..pb::Hello::default()
        }))
        .await;
        let Body::HelloAck(ack) = self.hear().await else {
            panic!("no answer to the hello");
        };
        let params = ack.password_params.unwrap();
        Argon2Settings {
            salt: params.salt,
            memory_kib: params.memory_kib,
            iterations: params.iterations,
            parallelism: params.parallelism,
        }
    }

    /// Proves the right password, and returns the decision of the host.
    async fn prove_the_password(&mut self, settings: &Argon2Settings) -> pb::AuthResult {
        let secret = derive_pake_secret(PASSWORD, settings).unwrap();
        let (session, payload) = PakeSession::start(PakeRole::Viewer, secret.as_ref());
        self.say(Body::Pake(pb::PakeMessage { payload })).await;
        let Body::Pake(answer) = self.hear().await else {
            panic!("no answer to the first proof");
        };
        let key = session.finish(&answer.payload).unwrap();
        let mac = key.confirmation(&self.connection.channel_binding().unwrap());
        self.say(Body::PakeConfirm(pb::PakeConfirm { mac })).await;
        let Body::PakeConfirm(_) = self.hear().await else {
            panic!("the password was right");
        };
        let Body::AuthResult(result) = self.hear().await else {
            panic!("no decision");
        };
        result
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_chooses_a_screen_for_an_old_password() {
    let (mut host, opening) = host_that_asks_which_screen();
    let mut viewer = SlowViewer::dial(&host).await;
    let settings = viewer.say_hello().await;
    set_password(&host, None);

    let decision = viewer.prove_the_password(&settings).await;

    assert!(!decision.granted);
    assert_eq!(decision.reason(), pb::CloseReason::AuthenticationFailed);
    viewer.connection.close(CloseReason::ViewerDisconnected);
    host.closing.cancel();
    (&mut host.serving).await.unwrap();
    assert_eq!(opening.asked.load(Ordering::SeqCst), 0);
    assert!(
        host.audit.events.lock().unwrap().is_empty(),
        "no failed try"
    );
}
