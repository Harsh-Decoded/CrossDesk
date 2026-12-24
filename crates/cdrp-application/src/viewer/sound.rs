//! Hears what the host plays.

use std::sync::Arc;
use std::time::Duration;

use cdrp_domain::{DeviceFingerprint, Permission, PermissionSet, SoundProblem};
use cdrp_protocol::convert::{sound_from_wire, sound_problem_from_wire};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message};
use tokio::sync::{Mutex, mpsc, watch};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::ports::{ByteReceiver, SoundError, SoundPlayer, ViewerEvent, ViewerObserver};
use crate::sharing::Sharing;
use crate::sound::{SoundBuffer, SoundPartners, SoundTurn};

/// The player stops when the host played nothing for so long. Until then it is ready for the
/// next sound. On a phone, other apps get their sound back when it stops.
const PLAYER_WAITS: Duration = Duration::from_secs(5);
/// How long to wait after the sound could not be played.
const RETRY: Duration = Duration::from_secs(5);
/// How long a network that is too slow for sound has only the picture to carry. Twice as long after
/// each new try, because a try costs the picture some seconds.
const PAUSE: Duration = Duration::from_secs(60);

/// What the viewer needs to let its person hear a host.
#[derive(Clone)]
pub struct ViewerSound {
    pub player: Arc<dyn SoundPlayer>,
    /// The same one that the host of this app has.
    pub partners: Arc<SoundPartners>,
}

impl std::fmt::Debug for ViewerSound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewerSound").finish_non_exhaustive()
    }
}

/// The sound of one session.
#[derive(Clone)]
pub(super) struct SoundListener {
    host: DeviceFingerprint,
    sound: ViewerSound,
    sharing: Sharing,
    /// What the person here wants.
    switched_on: Arc<watch::Sender<bool>>,
    /// The last word of the host.
    problem_there: Arc<watch::Sender<Option<SoundProblem>>>,
    network_is_too_slow: Arc<watch::Sender<bool>>,
    /// What the person here was told.
    told: Arc<watch::Sender<Option<SoundProblem>>>,
    events: Arc<dyn ViewerObserver>,
    one_stream: Arc<Mutex<()>>,
}

impl SoundListener {
    pub(super) fn new(
        sound: ViewerSound,
        host: DeviceFingerprint,
        permissions: watch::Receiver<PermissionSet>,
        events: Arc<dyn ViewerObserver>,
    ) -> Self {
        let (switched_on, is_on) = watch::channel(false);
        Self {
            host,
            sound,
            sharing: Sharing::new(Permission::Sound, permissions, is_on),
            switched_on: Arc::new(switched_on),
            problem_there: Arc::default(),
            network_is_too_slow: Arc::default(),
            told: Arc::default(),
            events,
            one_stream: Arc::default(),
        }
    }

    pub(super) fn switch(&self, on: bool) {
        self.switched_on.send_replace(on);
    }

    pub(super) fn host_says(&self, status: &pb::SoundStatus) {
        self.problem_there
            .send_replace(sound_problem_from_wire(status));
    }

    /// Asks the host for sound while the person here wants it, until the session is over.
    ///
    /// The host is asked only after it allowed it. An older host does not know the message and
    /// would end the session, but it also never allows it.
    pub(super) async fn ask(self, outgoing: mpsc::Sender<Body>, session_over: CancellationToken) {
        let asking = async {
            while self.sharing.until_on().await.is_ok() {
                tokio::select! {
                    biased;
                    ended = self.sharing.until_off() => if ended.is_err() { return },
                    () = self.ask_once(&outgoing) => return,
                }
                self.tell(None);
                if outgoing.send(sound_switch(false)).await.is_err() {
                    return;
                }
            }
        };
        session_over.run_until_cancelled(asking).await;
    }

    /// Ends when the host takes no messages any more.
    async fn ask_once(&self, outgoing: &mpsc::Sender<Body>) {
        let mut pause = PAUSE;
        loop {
            let turn = self.wait_for_turn().await;
            self.network_is_too_slow.send_replace(false);
            if outgoing.send(sound_switch(true)).await.is_err() {
                return;
            }
            let Hopeless::TooSlow = self.pass_on_problems().await else {
                // Meanwhile that device can hear this one.
                drop(turn);
                self.until_it_is_recorded().await;
                continue;
            };
            self.tell(Some(SoundProblem::SlowNetwork));
            if outgoing.send(sound_switch(false)).await.is_err() {
                return;
            }
            tokio::time::sleep(pause).await;
            pause *= 2;
        }
    }

    async fn wait_for_turn(&self) -> SoundTurn {
        let partners = &self.sound.partners;
        let try_ask = || partners.try_ask(self.host);
        if let Some(turn) = try_ask() {
            return turn;
        }
        self.tell(Some(SoundProblem::OtherDirection));
        partners.wait_for(try_ask).await
    }

    /// Tells the person here what the host says, until it is no use to wait for its sound.
    async fn pass_on_problems(&self) -> Hopeless {
        let mut problem_there = self.problem_there.subscribe();
        let mut too_slow = self.network_is_too_slow.subscribe();
        loop {
            let problem = *problem_there.borrow_and_update();
            self.tell(problem);
            if problem == Some(SoundProblem::NotRecorded) {
                return Hopeless::NotRecorded;
            }
            // Never an error: this holds both senders.
            tokio::select! {
                _ = problem_there.changed() => {}
                _ = too_slow.wait_for(|is_too_slow| *is_too_slow) => return Hopeless::TooSlow,
            }
        }
    }

    /// The host tries again from time to time, and says when it works.
    async fn until_it_is_recorded(&self) {
        let works = |now: &Option<_>| *now != Some(SoundProblem::NotRecorded);
        // Never an error: this holds the sender.
        let _ = self.problem_there.subscribe().wait_for(works).await;
    }

    fn tell(&self, problem: Option<SoundProblem>) {
        let is_new = self.told.send_if_modified(|told| {
            let is_new = *told != problem;
            *told = problem;
            is_new
        });
        if is_new {
            self.events
                .on_viewer_event(ViewerEvent::SoundChanged { problem });
        }
    }

    /// Plays one stream of the host, until it ends.
    pub(super) async fn receive(self, mut stream: ByteReceiver) {
        // After "off" and "on" the old stream can still have something to say.
        let _one_stream = self.one_stream.lock().await;
        let _turn = self.sound.partners.hears(self.host);
        let max = StreamKind::Sound.max_message_bytes();
        let mut playing: Option<Playing> = None;
        loop {
            let next = read_message::<_, pb::SoundPacket>(&mut stream, max);
            tokio::pin!(next);
            let next = loop {
                tokio::select! {
                    next = &mut next => break next,
                    _ = self.sharing.until_off(), if playing.is_some() => playing = None,
                    () = tokio::time::sleep(PLAYER_WAITS), if playing.is_some() => playing = None,
                }
            };
            let Ok(Some(packet)) = next else {
                return;
            };
            match sound_from_wire(&packet) {
                Ok(samples) if self.sharing.is_on() => {
                    let playing = playing.get_or_insert_with(|| self.start_player());
                    playing.sound.push(&samples);
                    if playing.sound.is_hopeless() {
                        self.network_is_too_slow.send_replace(true);
                    }
                }
                Ok(_) => {}
                Err(error) => tracing::debug!(%error, "sound that this version cannot play"),
            }
        }
    }

    fn start_player(&self) -> Playing {
        let sound = Arc::<SoundBuffer>::default();
        let stop = CancellationToken::new();
        let player = Arc::clone(&self.sound.player);
        tokio::spawn(keep_playing(player, Arc::clone(&sound), stop.clone()));
        Playing {
            sound,
            _stops_at_the_end: stop.drop_guard(),
        }
    }
}

fn sound_switch(on: bool) -> Body {
    Body::SoundSwitch(pb::SoundSwitch { on })
}

/// Why there is no use in waiting for sound now.
enum Hopeless {
    /// The host cannot record what it plays.
    NotRecorded,
    TooSlow,
}

/// The player runs until this is dropped.
struct Playing {
    sound: Arc<SoundBuffer>,
    _stops_at_the_end: DropGuard,
}

/// Without a player there is no sound, but the session goes on. The person may plug in headphones.
async fn keep_playing(
    player: Arc<dyn SoundPlayer>,
    sound: Arc<SoundBuffer>,
    stop: CancellationToken,
) {
    while !stop.is_cancelled() {
        let ended = tokio::task::spawn_blocking({
            let (player, sound, stop) = (Arc::clone(&player), Arc::clone(&sound), stop.clone());
            move || player.play(sound, &stop)
        })
        .await;
        if stop.is_cancelled() {
            return;
        }
        let error = match ended {
            Ok(Ok(())) => SoundError("it ended by itself".to_owned()),
            Ok(Err(error)) => error,
            Err(error) => SoundError(error.to_string()),
        };
        tracing::warn!(%error, "the sound of the other device cannot be played");
        stop.run_until_cancelled(tokio::time::sleep(RETRY)).await;
    }
}
