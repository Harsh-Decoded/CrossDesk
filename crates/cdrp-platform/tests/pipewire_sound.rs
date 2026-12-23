//! Recording and playing sound with a real PipeWire. The tests make outputs of their own, so they
//! need no sound card, but PipeWire and WirePlumber must run and there must be no other output.
//! That is so in the headless GNOME, not at a real desktop, so the tests are ignored by default:
//!
//!   scripts/headless-gnome.sh cargo test -p cdrp-platform --test pipewire_sound -- --ignored
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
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

/// All tests change what is the standard output: run one at a time.
static ONE_TEST_AT_A_TIME: Mutex<()> = Mutex::new(());

const TONE: f64 = 440.0;
const LOUD: f64 = 10_000.0;
const SECOND: usize = SAMPLE_RATE as usize;
/// Everything here takes far less, also on a slow computer.
const TOO_LONG: Duration = Duration::from_secs(10);

/// A failed test must not block the others, so a poisoned lock is still a lock.
fn one_test_at_a_time() -> MutexGuard<'static, ()> {
    ONE_TEST_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs one of the tools that come with PipeWire.
fn tool(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{program} {arguments:?}: {errors}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn wait_until(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + TOO_LONG;
    while !is_so() {
        assert!(
            Instant::now() < deadline,
            "not so after {TOO_LONG:?}: {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// An output or a microphone that is not real. It goes when the test ends.
struct Device(&'static str);

impl Device {
    /// An output that everybody can use at once, as the standard output.
    fn output(name: &'static str) -> Self {
        let output = Self::new(name, "Audio/Sink");
        output.make_standard();
        output
    }

    /// A microphone hears what is played to it.
    fn microphone(name: &'static str) -> Self {
        Self::new(name, "Audio/Source/Virtual")
    }

    fn new(name: &'static str, class: &str) -> Self {
        let factory = "factory.name=support.null-audio-sink object.linger=true";
        let ears = "audio.position=[FL FR]";
        let properties = format!("{{ {factory} node.name={name} media.class={class} {ears} }}");
        tool("pw-cli", &["create-node", "adapter", &properties]);
        wait_until("the device is there", || {
            tool("pw-link", &["-o"]).contains(name)
        });
        Self(name)
    }

    fn make_standard(&self) {
        let value = format!("{{ \"name\": \"{}\" }}", self.0);
        let wish = "default.configured.audio.sink";
        tool("pw-metadata", &["0", wish, &value, "Spa:String:JSON"]);
        wait_until("it is the standard output", || {
            tool("pw-metadata", &["0", "default.audio.sink"]).contains(self.0)
        });
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = Command::new("pw-cli").args(["destroy", self.0]).output();
    }
}

/// Another app that plays a tone.
struct Music {
    app: Child,
    _file: tempfile::NamedTempFile,
}

impl Music {
    fn start() -> Self {
        Self::play(LOUD, &[])
    }

    /// The output `0` means that nothing connects the app by itself.
    fn much_louder_into(microphone: &Device) -> Self {
        let voice = Self::play(3.0 * LOUD, &["--target", "0", "-P", "{ node.name=voice }"]);
        wait_until("the voice is there", || {
            tool("pw-link", &["-o"]).contains("voice:output_FR")
        });
        for ear in ["FL", "FR"] {
            let to = format!("{}:input_{ear}", microphone.0);
            tool("pw-link", &[&format!("voice:output_{ear}"), &to]);
        }
        voice
    }

    fn play(loud: f64, arguments: &[&str]) -> Self {
        let mut file = tempfile::Builder::new().suffix(".wav").tempfile().unwrap();
        let sound = tone(loud, 0, 30 * SECOND);
        file.write_all(&wave_file(&sound)).unwrap();
        let mut app = Command::new("pw-play");
        app.args(arguments).arg(file.path()).stdout(Stdio::null());
        Self {
            app: app.spawn().unwrap(),
            _file: file,
        }
    }
}

impl Drop for Music {
    fn drop(&mut self) {
        let _ = self.app.kill();
        let _ = self.app.wait();
    }
}

/// So many moments of the tone, the same for both ears.
fn tone(loud: f64, first: usize, moments: usize) -> Vec<i16> {
    (first..first + moments)
        .flat_map(|moment| {
            let time = moment as f64 / f64::from(SAMPLE_RATE);
            let sample = (std::f64::consts::TAU * TONE * time).sin() * loud;
            [sample.round() as i16; CHANNELS]
        })
        .collect()
}

fn wave_file(samples: &[i16]) -> Vec<u8> {
    let bytes = samples.iter().flat_map(|sample| sample.to_le_bytes());
    let bytes = bytes.collect::<Vec<_>>();
    let size = bytes.len() as u32;
    let moment_bytes = CHANNELS as u16 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend((CHANNELS as u16).to_le_bytes());
    file.extend(SAMPLE_RATE.to_le_bytes());
    file.extend((SAMPLE_RATE * u32::from(moment_bytes)).to_le_bytes());
    file.extend(moment_bytes.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(bytes);
    file
}

/// Something that runs on a thread of its own until it is told to stop.
struct Running {
    thread: JoinHandle<Result<(), SoundError>>,
    stop: CancellationToken,
}

impl Running {
    fn start(
        run: impl FnOnce(&CancellationToken) -> Result<(), SoundError> + Send + 'static,
    ) -> Self {
        let stop = CancellationToken::new();
        let thread = std::thread::spawn({
            let stop = stop.clone();
            move || run(&stop)
        });
        Self { thread, stop }
    }

    fn end(self) {
        assert!(!self.thread.is_finished(), "it ended by itself");
        let told = Instant::now();
        self.stop.cancel();
        self.thread.join().unwrap().unwrap();
        assert!(told.elapsed() < Duration::from_millis(500));
    }
}

/// The recorder of the app, and what it gives.
struct Recording {
    recorder: Running,
    packets: broadcast::Receiver<SharedPacket>,
    problem: watch::Receiver<Option<SoundProblem>>,
}

impl Recording {
    fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let adapters = host_adapters(&PlatformConfig {
            data_dir: folder.path().to_path_buf(),
            test_pattern: true,
            codec: CodecLibrary::built_in(),
        });
        let recorder = adapters.sound.unwrap();
        let (to, packets) = broadcast::channel(10_000);
        let (tell, problem) = watch::channel(None);
        let intake = SoundIntake::new(to, tell);
        Self {
            recorder: Running::start(move |stop| recorder.record(intake, stop)),
            packets,
            problem,
        }
    }

    /// Everything that came until now.
    fn take(&mut self) -> Vec<i16> {
        let mut heard = Vec::new();
        while let Ok(packet) = self.packets.try_recv() {
            heard.extend(sound_from_wire(&packet).unwrap());
        }
        heard
    }

    /// Waits for so many moments of sound.
    fn hear(&mut self, moments: usize) -> Vec<i16> {
        let deadline = Instant::now() + TOO_LONG;
        let mut heard = Vec::new();
        while heard.len() < moments * CHANNELS {
            assert!(!self.recorder.thread.is_finished(), "it ended by itself");
            assert!(Instant::now() < deadline, "only {} samples", heard.len());
            std::thread::sleep(Duration::from_millis(5));
            heard.extend(self.take());
        }
        heard
    }

    /// From now on the tone must come, for a second without a gap and in the right pitch. That need
    /// not be the first second: when an app starts or ends, or the computer is busy, PipeWire
    /// itself loses sound now and then.
    fn hears_the_tone(&mut self) {
        self.forget_what_came();
        let deadline = Instant::now() + TOO_LONG;
        loop {
            let heard = self.hear(SECOND);
            let (breaks, pitch) = (breaks(&heard), pitch(&heard));
            if breaks == 0 && (TONE - 5.0..TONE + 5.0).contains(&pitch) {
                break;
            }
            assert!(Instant::now() < deadline, "{breaks} breaks, {pitch} Hz");
        }
        assert_eq!(*self.problem.borrow(), None);
    }

    fn hears_nothing(&mut self) {
        self.forget_what_came();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(self.take(), Vec::<i16>::new());
    }

    /// Also what is still on its way.
    fn forget_what_came(&mut self) {
        std::thread::sleep(Duration::from_millis(300));
        self.take();
    }

    fn says_that_there_is_no_output(&self) {
        let no_output = Some(SoundProblem::NoOutput);
        wait_until("no output", || *self.problem.borrow() == no_output);
    }
}

/// How many samples do not follow from the two before them, as they do in a tone of this pitch.
fn breaks(heard: &[i16]) -> usize {
    let twice_cos = 2.0 * (std::f64::consts::TAU * TONE / f64::from(SAMPLE_RATE)).cos();
    let is_break = |samples: &&[i16]| {
        // Every other sample is for the other ear.
        let [a, _, b, _, c] = samples else {
            return true;
        };
        (twice_cos * f64::from(*b) - f64::from(*a) - f64::from(*c)).abs() > 60.0
    };
    heard.windows(5).filter(is_break).count()
}

fn pitch(heard: &[i16]) -> f64 {
    let goes_up = |samples: &&[i16]| matches!(samples, [a, _, b] if *a < 0 && *b >= 0);
    let waves = heard.windows(3).filter(goes_up).count();
    waves as f64 * f64::from(SAMPLE_RATE) / heard.len() as f64
}

/// The player of the app with a tone that comes over the network.
struct Playing {
    player: Running,
    network: Running,
}

impl Playing {
    fn start() -> Self {
        let player = sound_player().unwrap();
        let buffer = Arc::<SoundBuffer>::default();
        let network = Running::start({
            let buffer = Arc::clone(&buffer);
            move |stop| {
                send_the_tone(&buffer, stop);
                Ok(())
            }
        });
        Self {
            player: Running::start(move |stop| player.play(buffer, stop)),
            network,
        }
    }

    fn end(self) {
        self.player.end();
        self.network.end();
    }
}

fn send_the_tone(to: &SoundBuffer, stop: &CancellationToken) {
    let started = Instant::now();
    let mut sent = 0;
    while !stop.is_cancelled() {
        while (sent as f64) < started.elapsed().as_secs_f64() * f64::from(SAMPLE_RATE) {
            let moments = PACKET_SAMPLES / CHANNELS;
            to.push(&tone(LOUD, sent, moments));
            sent += moments;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn records_what_an_app_plays_also_when_the_output_is_muted() {
    let _one = one_test_at_a_time();
    let _output = Device::output("speakers");
    let _music = Music::start();
    let mut recording = Recording::start();
    recording.hears_the_tone();

    let output = "@DEFAULT_AUDIO_SINK@";
    tool("wpctl", &["set-mute", output, "1"]);
    wait_until("the output is muted", || {
        tool("wpctl", &["get-volume", output]).contains("MUTED")
    });
    recording.hears_the_tone();
    recording.recorder.end();
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn without_an_output_it_records_no_microphone_and_waits() {
    let _one = one_test_at_a_time();
    let microphone = Device::microphone("microphone");
    let _voice = Music::much_louder_into(&microphone);
    let mut recording = Recording::start();
    recording.says_that_there_is_no_output();
    recording.hears_nothing();

    let _output = Device::output("speakers");
    let _music = Music::start();
    recording.hears_the_tone();
    recording.recorder.end();
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn a_microphone_that_someone_connects_is_not_heard() {
    let _one = one_test_at_a_time();
    let microphone = Device::microphone("microphone");
    let _voice = Music::much_louder_into(&microphone);
    let _output = Device::output("speakers");
    let _music = Music::start();
    let mut recording = Recording::start();
    recording.hears_the_tone();

    let this_program = std::env::current_exe().unwrap();
    let this_program = this_program.file_name().unwrap().to_str().unwrap();
    let ear = format!("{this_program}:input_FL");
    tool("pw-link", &["microphone:capture_FL", &ear]);
    recording.says_that_there_is_no_output();
    let before = recording.take();
    let loudest = before.into_iter().max().unwrap_or_default();
    assert!(f64::from(loudest) < 1.1 * LOUD, "{loudest}");
    recording.hears_nothing();

    tool("pw-link", &["-d", "microphone:capture_FL", &ear]);
    recording.hears_the_tone();
    recording.recorder.end();
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn a_recording_follows_the_standard_output() {
    let _one = one_test_at_a_time();
    let first = Device::output("speakers");
    let _music = Music::start();
    let mut recording = Recording::start();
    recording.hears_the_tone();

    let second = Device::output("headphones");
    recording.hears_the_tone();
    drop(second);
    recording.hears_the_tone();
    drop(first);
    recording.says_that_there_is_no_output();
    recording.recorder.end();
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn starting_again_and_again_silences_nobody() {
    let _one = one_test_at_a_time();
    let _output = Device::output("speakers");
    let _music = Music::start();
    for _ in 0..20 {
        let mut recording = Recording::start();
        recording.hear(SECOND / 20);
        recording.recorder.end();
    }
    let mut recording = Recording::start();
    recording.hears_the_tone();
    recording.recorder.end();
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn plays_a_tone_on_the_standard_output_and_follows_it() {
    let _one = one_test_at_a_time();
    let playing = Playing::start();
    std::thread::sleep(Duration::from_millis(500));
    let _first = Device::output("speakers");
    let mut recording = Recording::start();
    recording.hears_the_tone();

    let _second = Device::output("headphones");
    recording.hears_the_tone();
    playing.end();
    recording.recorder.end();
}

#[test]
#[ignore = "needs PipeWire without a sound card: scripts/headless-gnome.sh"]
fn playing_starts_and_ends_quickly_again_and_again() {
    let _one = one_test_at_a_time();
    let _output = Device::output("speakers");
    let mut recording = Recording::start();
    for _ in 0..20 {
        let playing = Playing::start();
        recording.hear(SECOND / 20);
        playing.end();
        recording.take();
    }
    recording.recorder.end();
}
