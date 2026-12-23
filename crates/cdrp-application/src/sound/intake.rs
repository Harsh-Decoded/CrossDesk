//! From the recording of a device to packets for everybody who listens.

use std::sync::Arc;

use cdrp_domain::SoundProblem;
use cdrp_domain::sound::PACKET_SAMPLES;
use cdrp_protocol::convert::sound_to_wire;
use cdrp_protocol::pb;
use tokio::sync::{broadcast, watch};

/// One packet, the same for everybody who listens.
pub type SharedPacket = Arc<pb::SoundPacket>;

/// Silent packets that still go out after a sound: half a second. A short pause is not worth
/// stopping for, and the viewer sees that the sound ended and did not get lost.
const SILENT_PACKETS: usize = 50;

/// Takes what a recorder hears. While nothing plays, nothing is sent.
pub struct SoundIntake {
    packets: broadcast::Sender<SharedPacket>,
    problem: watch::Sender<Option<SoundProblem>>,
    /// The beginning of the next packet.
    started: Vec<i16>,
    /// Silent packets since the last sound.
    silent: usize,
}

impl std::fmt::Debug for SoundIntake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundIntake").finish_non_exhaustive()
    }
}

impl SoundIntake {
    pub fn new(
        packets: broadcast::Sender<SharedPacket>,
        problem: watch::Sender<Option<SoundProblem>>,
    ) -> Self {
        Self {
            packets,
            problem,
            started: Vec::with_capacity(PACKET_SAMPLES),
            silent: SILENT_PACKETS,
        }
    }

    /// The recording runs now, whether something plays or not.
    pub fn output_found(&self) {
        self.tell(None);
    }

    /// There are no loudspeakers and no headphones.
    pub fn no_output(&self) {
        self.tell(Some(SoundProblem::NoOutput));
    }

    /// What was heard, in the format of [`cdrp_domain::sound`]. Any length, also zeros.
    pub fn sound(&mut self, mut samples: &[i16]) {
        while !samples.is_empty() {
            let missing = PACKET_SAMPLES - self.started.len();
            let (now, later) = samples.split_at(missing.min(samples.len()));
            self.started.extend_from_slice(now);
            samples = later;
            if self.started.len() == PACKET_SAMPLES {
                self.send_packet();
                self.started.clear();
            }
        }
    }

    fn send_packet(&mut self) {
        if self.started.iter().any(|sample| *sample != 0) {
            self.silent = 0;
        } else if self.silent < SILENT_PACKETS {
            self.silent += 1;
        } else {
            return;
        }
        // Fails when nobody listens just now.
        let _ = self.packets.send(Arc::new(sound_to_wire(&self.started)));
    }

    fn tell(&self, problem: Option<SoundProblem>) {
        self.problem.send_if_modified(|now| {
            let is_new = *now != problem;
            *now = problem;
            is_new
        });
    }
}

#[cfg(test)]
mod tests {
    use cdrp_protocol::convert::sound_from_wire;

    use super::*;

    fn intake() -> (SoundIntake, broadcast::Receiver<SharedPacket>) {
        let (packets, received) = broadcast::channel(1000);
        (
            SoundIntake::new(packets, watch::Sender::new(None)),
            received,
        )
    }

    fn received(packets: &mut broadcast::Receiver<SharedPacket>) -> Vec<Vec<i16>> {
        std::iter::from_fn(|| packets.try_recv().ok())
            .map(|packet| sound_from_wire(&packet).unwrap())
            .collect()
    }

    #[test]
    fn sound_of_any_length_becomes_equal_packets() {
        let (mut intake, mut packets) = intake();
        let heard: Vec<i16> = (1..=3000).collect();
        for part in heard.chunks(700) {
            intake.sound(part);
        }
        let sent = received(&mut packets);
        assert_eq!(sent.len(), 3000 / PACKET_SAMPLES);
        assert!(sent.iter().all(|packet| packet.len() == PACKET_SAMPLES));
        assert_eq!(sent.concat(), heard[..sent.len() * PACKET_SAMPLES]);
    }

    #[test]
    fn silence_is_not_sent() {
        let (mut intake, mut packets) = intake();
        let silence = [0; PACKET_SAMPLES * 200];
        intake.sound(&silence);
        assert!(received(&mut packets).is_empty(), "nothing played yet");

        intake.sound(&[5; PACKET_SAMPLES]);
        intake.sound(&silence);
        assert_eq!(received(&mut packets).len(), 1 + SILENT_PACKETS);

        intake.sound(&[5; PACKET_SAMPLES]);
        assert_eq!(
            received(&mut packets).len(),
            1,
            "at once when it plays again"
        );
    }
}
