//! The sound of a phone: what it plays itself (Android), and what it plays of another device.
//!
//! The core decides when, the app records and plays. Between them, sound is always 48 000 samples a
//! second for the left ear and as many for the right one, in turns, each 16 bits with the lower
//! byte first.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{SoundError, SoundPlayer, SoundRecorder};
use cdrp_application::sound::{SoundBuffer, SoundIntake};
use cdrp_domain::sound::PACKET_SAMPLES;

use crate::error::PhoneError;

const PACKET_TIME: Duration = Duration::from_millis(10);

/// Records what this phone plays, all apps together, and never its microphone (Android).
///
/// It is used only while somebody listens. The calls come one after the other, from threads of
/// the core. After an exception the core tries again a few seconds later, and the session goes on.
#[uniffi::export(with_foreign)]
pub trait SoundSource: Send + Sync {
    fn start(&self) -> Result<(), PhoneError>;
    /// What came since the last call. Waits for it, but not for long: empty if nothing came.
    fn next_sound(&self) -> Result<Vec<u8>, PhoneError>;
    /// Comes also after a `start` that failed.
    fn stop(&self) -> Result<(), PhoneError>;
}

pub(crate) struct PhoneRecorder(pub Arc<dyn SoundSource>);

impl PhoneRecorder {
    fn pass_on(&self, mut to: SoundIntake, stop: &CancellationToken) -> Result<(), PhoneError> {
        self.0.start()?;
        to.output_found();
        while !stop.is_cancelled() {
            let bytes = self.0.next_sound()?;
            let (samples, _) = bytes.as_chunks();
            let samples: Vec<i16> = samples.iter().copied().map(i16::from_le_bytes).collect();
            to.sound(&samples);
        }
        Ok(())
    }
}

impl SoundRecorder for PhoneRecorder {
    fn record(&self, to: SoundIntake, stop: &CancellationToken) -> Result<(), SoundError> {
        let recorded = self.pass_on(to, stop);
        finish(recorded, self.0.stop())
    }
}

/// Plays the sound of the other device where this phone plays everything else.
///
/// The calls come one after the other, from threads of the core. After an exception the core tries
/// again a few seconds later, and the session goes on.
#[uniffi::export(with_foreign)]
pub trait SoundOutput: Send + Sync {
    /// The other device plays something now. From here to `stop`, other apps are silent.
    fn start(&self) -> Result<(), PhoneError>;
    /// Plays this after what came before, and waits until there is room for it. `false` if
    /// something else has the loudspeakers for a moment, such as a call. Then this sound is lost.
    fn play(&self, sound: Vec<u8>) -> Result<bool, PhoneError>;
    /// Comes also after a `start` that failed.
    fn stop(&self) -> Result<(), PhoneError>;
}

pub(crate) struct PhonePlayer {
    output: Arc<dyn SoundOutput>,
    /// A phone shows one session at a time, but the sound of the one before can still be ending.
    one_at_a_time: Mutex<()>,
}

impl PhonePlayer {
    pub fn new(output: Arc<dyn SoundOutput>) -> Self {
        Self {
            output,
            one_at_a_time: Mutex::default(),
        }
    }

    fn pass_on(&self, from: &SoundBuffer, stop: &CancellationToken) -> Result<(), PhoneError> {
        self.output.start()?;
        while !stop.is_cancelled() {
            let mut samples = [0; PACKET_SAMPLES];
            from.fill(&mut samples);
            let bytes = samples.into_iter().flat_map(i16::to_le_bytes).collect();
            if !self.output.play(bytes)? {
                // Whatever is played later has to be new.
                std::thread::sleep(PACKET_TIME);
            }
        }
        Ok(())
    }
}

impl SoundPlayer for PhonePlayer {
    fn play(&self, from: Arc<SoundBuffer>, stop: &CancellationToken) -> Result<(), SoundError> {
        let turn = self.one_at_a_time.lock();
        let _turn = turn.unwrap_or_else(PoisonError::into_inner);
        if stop.is_cancelled() {
            return Ok(());
        }
        let played = self.pass_on(&from, stop);
        finish(played, self.output.stop())
    }
}

/// What went wrong first is what counts.
fn finish(done: Result<(), PhoneError>, stopped: Result<(), PhoneError>) -> Result<(), SoundError> {
    done.and(stopped)
        .map_err(|error| SoundError(error.to_string()))
}
