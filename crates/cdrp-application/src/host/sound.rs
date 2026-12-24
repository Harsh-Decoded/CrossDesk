//! Sends what this device plays to one viewer.

use std::sync::Arc;

use cdrp_domain::{DeviceFingerprint, Permission, PermissionSet, SessionId, SoundProblem};
use cdrp_protocol::convert::sound_problem_to_wire;
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, write_message};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc, watch};
use tokio_util::sync::CancellationToken;

use super::recording::{Listening, SharedRecording};
use crate::error::SessionError;
use crate::ports::{ByteSender, PeerConnection};
use crate::sharing::Sharing;
use crate::sound::{SharedPacket, SoundPartners, SoundTurn};

/// Where the sound of this device comes from, for all sessions together.
#[derive(Clone)]
pub(super) struct SoundSource {
    pub recording: Arc<SharedRecording>,
    pub partners: Arc<SoundPartners>,
}

pub(super) struct SoundSender {
    source: SoundSource,
    connection: Arc<dyn PeerConnection>,
    session_id: SessionId,
    viewer: DeviceFingerprint,
    sharing: Sharing,
    outgoing: mpsc::Sender<Body>,
}

impl SoundSender {
    /// `wanted` says whether the viewer asked for sound.
    pub(super) fn new(
        source: SoundSource,
        connection: Arc<dyn PeerConnection>,
        session: (SessionId, DeviceFingerprint),
        (permissions, wanted): (watch::Receiver<PermissionSet>, watch::Receiver<bool>),
        outgoing: mpsc::Sender<Body>,
    ) -> Self {
        let (session_id, viewer) = session;
        Self {
            source,
            connection,
            session_id,
            viewer,
            sharing: Sharing::new(Permission::Sound, permissions, wanted),
            outgoing,
        }
    }

    /// Sends sound while the viewer wants it and may have it, until the session is over. Whatever
    /// goes wrong here does not end the session.
    pub(super) async fn run(self, session_over: CancellationToken) {
        let sending = async {
            while self.sharing.until_on().await.is_ok() {
                tokio::select! {
                    biased;
                    ended = self.sharing.until_off() => if ended.is_err() { return },
                    ended = self.send() => if let Err(error) = ended {
                        tracing::warn!(session = %self.session_id, %error, "cannot send sound");
                        // Not again and again: the viewer can switch it off and on.
                        if self.sharing.until_off().await.is_err() {
                            return;
                        }
                    }
                }
            }
        };
        session_over.run_until_cancelled(sending).await;
    }

    /// Ends when the sound is off, or with an error.
    async fn send(&self) -> Result<(), SessionError> {
        loop {
            let turn = self.wait_for_turn().await?;
            let mut listening = self.source.recording.listen();
            match self.send_recording(&listening).await? {
                Pause::SwitchedOff => return Ok(()),
                Pause::OtherWay => {}
                Pause::NotRecorded => {
                    // Meanwhile this device can hear the other one.
                    drop(turn);
                    let works = |now: &Option<_>| *now != Some(SoundProblem::NotRecorded);
                    let works = listening.problem.wait_for(works).await;
                    works.map_err(|_| SessionError::StreamEnded)?;
                }
            }
        }
    }

    async fn wait_for_turn(&self) -> Result<SoundTurn, SessionError> {
        let partners = &self.source.partners;
        let try_send = || partners.try_send(self.viewer);
        if let Some(turn) = try_send() {
            return Ok(turn);
        }
        self.tell(Some(SoundProblem::OtherDirection)).await?;
        Ok(partners.wait_for(try_send).await)
    }

    async fn send_recording(&self, listening: &Listening) -> Result<Pause, SessionError> {
        let stream = self.connection.open_unidirectional(StreamKind::Sound);
        let stream = stream.await?;
        let _started = LoggedSound::start(self);
        tokio::select! {
            ended = self.tell_problems(listening.problem.clone()) => ended,
            ended = self.send_packets(stream, listening.packets.resubscribe()) => ended,
            () = self.source.partners.until_it_goes_first(self.viewer) => Ok(Pause::OtherWay),
        }
    }

    /// The viewer gets an answer after it switched the sound on, and again after every change.
    async fn tell_problems(
        &self,
        mut problem: watch::Receiver<Option<SoundProblem>>,
    ) -> Result<Pause, SessionError> {
        loop {
            let now = *problem.borrow_and_update();
            self.tell(now).await?;
            if now == Some(SoundProblem::NotRecorded) {
                return Ok(Pause::NotRecorded);
            }
            let changed = problem.changed().await;
            changed.map_err(|_| SessionError::StreamEnded)?;
        }
    }

    async fn tell(&self, problem: Option<SoundProblem>) -> Result<(), SessionError> {
        if let Some(problem) = problem {
            tracing::info!(
                event = "sound.unavailable",
                session = %self.session_id,
                ?problem,
                "a viewer gets no sound"
            );
        }
        let status = pb::SoundStatus {
            problem: sound_problem_to_wire(problem).into(),
        };
        let told = self.outgoing.send(Body::SoundStatus(status)).await;
        told.map_err(|_| SessionError::StreamEnded)
    }

    async fn send_packets(
        &self,
        mut stream: ByteSender,
        mut packets: broadcast::Receiver<SharedPacket>,
    ) -> Result<Pause, SessionError> {
        let max = StreamKind::Sound.max_message_bytes();
        loop {
            match packets.recv().await {
                // Looked at again for each packet: it may have been taken away while this waited.
                Ok(packet) if self.sharing.is_on() => {
                    write_message(&mut stream, packet.as_ref(), max).await?;
                }
                Ok(_) => return Ok(Pause::SwitchedOff),
                // The network was too slow. What is late is left out.
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return Err(SessionError::StreamEnded),
            }
        }
    }
}

/// Why no sound is sent for now.
enum Pause {
    /// The viewer does not want it, or may not have it any more.
    SwitchedOff,
    /// Both devices began at the same moment, and the other one goes first.
    OtherWay,
    /// This device cannot record what it plays. It is tried again from time to time.
    NotRecorded,
}

/// Notes in the log when a viewer begins to hear this device, and when that ends.
struct LoggedSound<'a>(&'a SoundSender);

impl<'a> LoggedSound<'a> {
    fn start(sender: &'a SoundSender) -> Self {
        let session = sender.session_id;
        tracing::info!(event = "sound.started", %session, "a viewer hears this device");
        Self(sender)
    }
}

impl Drop for LoggedSound<'_> {
    fn drop(&mut self) {
        let sharing = &self.0.sharing;
        let reason = if !sharing.is_allowed() {
            "not allowed any more"
        } else if !sharing.is_on() {
            "switched off by the viewer"
        } else {
            "there is nothing to send, or the session is over"
        };
        let session = self.0.session_id;
        tracing::info!(event = "sound.stopped", %session, reason, "a viewer stopped hearing it");
    }
}
