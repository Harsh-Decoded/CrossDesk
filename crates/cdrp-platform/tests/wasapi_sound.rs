//! Sound on a real Windows computer: the player plays a tone and the recorder hears it. That needs
//! loudspeakers or headphones, so this test is ignored by default. Close other apps that play
//! something, then:
//!
//!   cargo test -p cdrp-platform --test wasapi_sound -- --ignored --nocapture
//!
//! It also says how loud the tone was heard. Mute the computer and run it again to see whether a
//! muted computer is still heard.
#![cfg(target_os = "windows")]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::f64::consts::TAU;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_application::ports::SoundError;
use cdrp_application::sound::{SharedPacket, SoundBuffer, SoundIntake};
use cdrp_domain::SoundProblem;
use cdrp_domain::sound::{CHANNELS, PACKET_SAMPLES, SAMPLE_RATE};
use cdrp_platform::{CodecLibrary, PlatformConfig, host_adapters, sound_player};
use cdrp_protocol::convert::sound_from_wire;
use tokio::sync::{broadcast, watch};

const TONE: f64 = 440.0;
/// A tenth of the loudest, to be kind to the person beside the loudspeakers.
const PLAYED_LOUDNESS: f64 = 3000.0;
const PACKET_TIME: Duration = Duration::from_millis(10);
/// Moments in which the tone is looked for at once: 50 ms. In a longer piece the tone would seem
/// wrong when [`SoundBuffer`] plays half a percent faster to catch up.
const PIECE: usize = SAMPLE_RATE as usize / 20;

/// A recorder or a player on a thread of its own, as in the app.
struct Running {
    stop: CancellationToken,
    thread: JoinHandle<Result<(), SoundError>>,
}

impl Running {
    fn start(
        work: impl FnOnce(&CancellationToken) -> Result<(), SoundError> + Send + 'static,
    ) -> Self {
        let stop = CancellationToken::new();
        let thread = std::thread::spawn({
            let stop = stop.clone();
            move || work(&stop).inspect_err(|error| eprintln!("it ended by itself: {error}"))
        });
        Self { stop, thread }
    }

    /// It must end soon, and without an error.
    fn stop(self) {
        let told = Instant::now();
        self.stop.cancel();
        self.thread.join().unwrap().unwrap();
        let took = told.elapsed();
        assert!(took < Duration::from_millis(500), "it took {took:?}");
    }
}

struct Recording {
    running: Running,
    packets: broadcast::Receiver<SharedPacket>,
    problem: watch::Receiver<Option<SoundProblem>>,
}

fn record() -> Recording {
    let adapters = host_adapters(&PlatformConfig {
        data_dir: std::env::temp_dir(),
        test_pattern: true,
        codec: CodecLibrary::built_in(),
    });
    let recorder = adapters.sound.unwrap();
    let (packets, received) = broadcast::channel(1000);
    // Something that a recorder never says, so that its first word is seen.
    let (problem, told) = watch::channel(Some(SoundProblem::NotRecorded));
    let intake = SoundIntake::new(packets, problem);
    Recording {
        running: Running::start(move |stop| recorder.record(intake, stop)),
        packets: received,
        problem: told,
    }
}

impl Recording {
    /// `None` if there is an output, otherwise why not.
    fn first_word(&self) -> Option<SoundProblem> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while *self.problem.borrow() == Some(SoundProblem::NotRecorded) {
            let is_running = !self.running.thread.is_finished();
            assert!(is_running, "the recording ended by itself, see above");
            assert!(Instant::now() < deadline, "it says nothing about an output");
            std::thread::sleep(Duration::from_millis(10));
        }
        *self.problem.borrow()
    }

    /// Everything that was heard until now, for the left ear.
    fn heard(&mut self) -> Vec<i16> {
        std::iter::from_fn(|| self.packets.try_recv().ok())
            .flat_map(|packet| sound_from_wire(&packet).unwrap())
            .step_by(CHANNELS)
            .collect()
    }
}

fn play(sound: &Arc<SoundBuffer>) -> Running {
    let player = sound_player().unwrap();
    let sound = Arc::clone(sound);
    Running::start(move |stop| player.play(sound, stop))
}

/// Puts a tone into `sound` as it would come over the network.
fn send_tone(sound: &SoundBuffer, time: Duration) {
    let started = Instant::now();
    let mut phase: f64 = 0.0;
    for number in 0..time.div_duration_f64(PACKET_TIME) as u32 {
        let mut packet = [0; PACKET_SAMPLES];
        for moment in packet.chunks_mut(CHANNELS) {
            moment.fill((phase.sin() * PLAYED_LOUDNESS) as i16);
            phase += TAU * TONE / f64::from(SAMPLE_RATE);
        }
        sound.push(&packet);
        let next = started + PACKET_TIME * (number + 1);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

/// How loud the tone is in `piece`, and which part of all the sound in it is the tone.
fn find_tone(piece: &[i16]) -> (f64, f64) {
    let (mut sine, mut cosine, mut everything) = (0.0, 0.0, 0.0);
    for (number, sample) in piece.iter().enumerate() {
        let (angle_sine, angle_cosine) =
            (TAU * TONE * number as f64 / f64::from(SAMPLE_RATE)).sin_cos();
        let sample = f64::from(*sample);
        sine += sample * angle_sine;
        cosine += sample * angle_cosine;
        everything += sample * sample;
    }
    let moments = piece.len() as f64;
    let loudness = sine.hypot(cosine) * 2.0 / moments;
    (loudness, loudness * loudness / 2.0 * moments / everything)
}

#[test]
#[ignore = "needs loudspeakers or headphones, and plays a tone"]
fn the_recorder_hears_what_the_player_plays() {
    let mut recording = record();
    assert_eq!(recording.first_word(), None, "there must be an output");
    let sound = Arc::<SoundBuffer>::default();
    let playing = play(&sound);
    send_tone(&sound, Duration::from_secs(3));
    playing.stop();
    std::thread::sleep(Duration::from_millis(300));
    let heard = recording.heard();
    recording.running.stop();

    let begins = heard.iter().position(|sample| *sample != 0);
    let begins = begins.unwrap_or_else(|| panic!("nothing was heard. Is this computer muted?"));
    // Not the first and the last half second: the output needs a moment to start.
    let tone = heard.get(begins + 10 * PIECE..begins + 50 * PIECE);
    let tone = tone.unwrap_or_else(|| panic!("it was heard for too short a time"));
    let mut quietest = f64::MAX;
    for (number, piece) in tone.chunks(PIECE).enumerate() {
        let (loudness, part) = find_tone(piece);
        assert!(part > 0.9, "piece {number}: only {part:.2} is the tone");
        quietest = quietest.min(loudness);
    }
    let percent = quietest / PLAYED_LOUDNESS * 100.0;
    eprintln!("The tone was heard at {percent:.0} percent of the loudness that was played.");
}

#[test]
fn the_recorder_says_whether_there_is_an_output_and_ends_when_told() {
    let recording = record();
    let problem = recording.first_word();
    let is_expected = matches!(problem, None | Some(SoundProblem::NoOutput));
    assert!(is_expected, "{problem:?}");
    recording.running.stop();
}

#[test]
fn the_player_goes_on_without_an_output_and_ends_when_told() {
    let playing = play(&Arc::default());
    std::thread::sleep(Duration::from_millis(500));
    let is_running = !playing.thread.is_finished();
    playing.stop();
    assert!(is_running);
}
