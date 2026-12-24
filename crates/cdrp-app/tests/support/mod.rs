//! Two devices on this machine, each with its own data folder and a pretended screen.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Barrier, LazyLock, Mutex};
use std::time::{Duration, Instant};

use cdrp_app::{
    Answer, App, AppConfig, AppListener, CancellationToken, Change, ConnectFailure, Connected,
    FileClipboard, HostPorts, HostScreen, Overview, SessionNews, SessionScreen, SignInService,
};
use cdrp_application::ports::{
    ClipboardPort, InputInjector, MediaError, SoundError, SoundPlayer, SoundRecorder, SystemError,
    VideoSink, VideoSource, VideoSourceFactory,
};
use cdrp_application::sound::{SoundBuffer, SoundIntake};
use cdrp_domain::sound::PACKET_SAMPLES;
use cdrp_domain::{EncodedFrame, InputEvent, MonitorInfo, Platform, VideoSettings};
use cdrp_presentation::{
    Ask, Brand, FileRow, LocalClock, LocalTime, Notice, Person, Presenter, Rights,
};
use cdrp_storage::AppPaths;
use tempfile::TempDir;
use zeroize::Zeroizing;

pub mod clipboard;

pub const PASSWORD: &str = "long enough pw";

/// Always the same day, so that no test depends on the time of day.
struct FixedClock;

impl LocalClock for FixedClock {
    fn now(&self) -> u64 {
        1_797_000_000
    }
    fn local(&self, _: u64) -> LocalTime {
        LocalTime {
            year: 2026,
            month: 12,
            day: 23,
            hour: 9,
            minute: 14,
        }
    }
}

#[derive(Clone)]
struct Pictures {
    /// Whether the mouse pointer is in the pictures of the newest session.
    pointer: Arc<AtomicBool>,
}

impl VideoSourceFactory for Pictures {
    fn create(&self, _: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        self.pointer.store(true, Ordering::SeqCst);
        Ok(Box::new(self.clone()))
    }
}

impl VideoSource for Pictures {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(vec![MonitorInfo {
            id: 0,
            x: 0,
            y: 0,
            name: "Screen".to_owned(),
            width: 1920,
            height: 1080,
            primary: true,
        }])
    }
    fn start(&mut self, _: u32, _: VideoSettings) -> Result<(), MediaError> {
        Ok(())
    }
    fn next_frame(&mut self) -> Result<Option<EncodedFrame>, MediaError> {
        std::thread::sleep(Duration::from_millis(20));
        Ok(None)
    }
    fn request_keyframe(&mut self) {}
    fn update_settings(&mut self, _: VideoSettings) -> Result<(), MediaError> {
        Ok(())
    }
    fn stop(&mut self) {}
    fn can_hide_pointer(&self) -> bool {
        true
    }
    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        self.pointer.store(shown, Ordering::SeqCst);
        Ok(())
    }
}

/// Everything that others do with the mouse and keyboard of a device.
#[derive(Default)]
pub struct Input(pub Mutex<Vec<InputEvent>>);

impl InputInjector for Input {
    fn inject(&self, event: &InputEvent, _: &MonitorInfo) -> Result<(), SystemError> {
        self.0.lock().unwrap().push(event.clone());
        Ok(())
    }
}

/// The sound of a device that never stops playing.
struct Tone(Arc<Told>);

impl SoundRecorder for Tone {
    fn record(&self, mut to: SoundIntake, stop: &CancellationToken) -> Result<(), SoundError> {
        let is_broken = || self.0.cannot_record.load(Ordering::Relaxed);
        if !is_broken() {
            let together = self.0.records_with.lock().unwrap().take();
            if let Some(together) = together {
                together.wait();
            }
            to.output_found();
        }
        while !stop.is_cancelled() {
            if is_broken() {
                return Err(SoundError("broken".to_owned()));
            }
            to.sound(&[1000; PACKET_SAMPLES]);
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

struct Speaker(Arc<Told>);

impl SoundPlayer for Speaker {
    fn play(&self, from: Arc<SoundBuffer>, stop: &CancellationToken) -> Result<(), SoundError> {
        let mut out = [0; PACKET_SAMPLES];
        while !stop.is_cancelled() {
            from.fill(&mut out);
            if out.iter().any(|sample| *sample != 0) {
                self.0.heard.store(true, Ordering::Relaxed);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

/// Remembers what an app is told.
#[derive(Default)]
pub struct Told {
    pub files: Mutex<Vec<FileRow>>,
    pub asks: Mutex<Vec<Ask>>,
    pub connected: Mutex<Vec<String>>,
    pub changes: AtomicU32,
    /// Something that is not silence came out of the speaker.
    pub heard: AtomicBool,
    /// Nobody hears this device, however much it plays.
    pub cannot_record: AtomicBool,
    /// The next recording that works begins at the same moment as the one of another device.
    pub records_with: Mutex<Option<Arc<Barrier>>>,
}

impl AppListener for Told {
    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::Relaxed);
    }
    fn file(&self, row: &FileRow) {
        self.files.lock().unwrap().push(row.clone());
    }
}

impl HostScreen for Told {
    fn someone_asks(&self, ask: &Ask, _: &Notice) {
        self.asks.lock().unwrap().push(ask.clone());
    }
    fn connected(&self, _: &Person, notice: &Notice) {
        self.connected.lock().unwrap().push(notice.title.clone());
    }
}

/// The window or page of one session.
#[derive(Default)]
pub struct Screen {
    pub news: Mutex<Vec<SessionNews>>,
}

impl VideoSink for Screen {
    fn on_frame(&self, _: EncodedFrame) {}
}

impl SessionScreen for Screen {
    fn on_news(&self, news: SessionNews) {
        self.news.lock().unwrap().push(news);
    }
}

pub struct Device {
    pub app: Arc<App>,
    pub told: Arc<Told>,
    /// Whether the newest visitor sees the mouse pointer of this device.
    pub pointer: Arc<AtomicBool>,
    pub input: Arc<Input>,
    pub port: u16,
    pub folder: TempDir,
}

/// What is special about a device.
pub struct Setup {
    /// It can already hold files of an earlier version.
    pub folder: TempDir,
    pub brand: Brand,
    pub platform: Platform,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    pub file_clipboard: FileClipboard,
    pub sign_in_service: Option<Arc<dyn SignInService>>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            brand: Brand::default(),
            platform: Platform::Linux,
            clipboard: None,
            file_clipboard: FileClipboard::None,
            sign_in_service: None,
        }
    }
}

impl Device {
    /// A device that others cannot reach yet.
    pub fn new(name: &str) -> Self {
        Self::with_brand(name, Brand::default())
    }

    pub fn with_brand(name: &str, brand: Brand) -> Self {
        Self::with(
            name,
            Setup {
                brand,
                ..Setup::default()
            },
        )
    }

    pub fn with(name: &str, setup: Setup) -> Self {
        let Setup {
            folder,
            brand,
            platform,
            clipboard,
            file_clipboard,
            sign_in_service,
        } = setup;
        let told = Arc::new(Told::default());
        let app = App::open(AppConfig {
            paths: AppPaths::in_folder(folder.path()),
            presenter: Arc::new(Presenter::new(brand, platform, Arc::new(FixedClock))),
            clipboard,
            file_clipboard,
            downloads: None,
            sound_player: Some(Arc::new(Speaker(told.clone()))),
            device_name: Some(name.to_owned()),
            sign_in_service,
            listener: told.clone(),
            runtime: tokio::runtime::Handle::current(),
        })
        .unwrap();
        let port = free_port();
        app.change(Change::Port(port.to_string())).unwrap();
        let pointer = Arc::new(AtomicBool::new(true));
        let input = Arc::new(Input::default());
        app.share_with(HostPorts {
            video: Arc::new(Pictures {
                pointer: Arc::clone(&pointer),
            }),
            input: input.clone(),
            sound: Some(Arc::new(Tone(told.clone()))),
            screen: told.clone(),
        });
        Self {
            app: Arc::new(app),
            told,
            pointer,
            input,
            port,
            folder,
        }
    }

    pub fn overview(&self) -> Overview {
        self.app.overview(&["192.168.1.24".parse().unwrap()])
    }

    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    pub async fn connect(
        &self,
        target: &str,
        password: Option<&str>,
    ) -> (Result<Connected, ConnectFailure>, Arc<Screen>) {
        let screen = Arc::new(Screen::default());
        let password = password.map(|password| Zeroizing::new(password.to_owned()));
        let never = CancellationToken::new();
        let result = self
            .app
            .connect(target, password, screen.clone(), &never)
            .await;
        if let Ok(connected) = &result {
            connected.session.set_sound(true);
        }
        (result, screen)
    }

    /// Answers the question that is on the screen, once it is there.
    pub async fn answer(&self, answer: Answer) -> Ask {
        eventually(|| self.overview().ask.is_some()).await;
        let ask = self.overview().ask.unwrap();
        self.app.answer(&ask.id, answer);
        ask
    }
}

pub const ALL_RIGHTS: Rights = Rights {
    hear: true,
    control: true,
    clipboard: true,
    files: true,
};

/// A port below 32768: the system never gives those to the sockets of tests that run meanwhile.
pub fn free_port() -> u16 {
    static BLOCK: LazyLock<(UdpSocket, u16)> = LazyLock::new(claim_ports);
    static ASKED: AtomicU16 = AtomicU16::new(1);
    loop {
        let port = BLOCK.1 + ASKED.fetch_add(1, Ordering::Relaxed);
        if UdpSocket::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
}

/// Test runs that share the machine must not get the same port. So each one takes a block of
/// ports, and shows that by holding the first of them until it ends.
fn claim_ports() -> (UdpSocket, u16) {
    (20_000..32_000)
        .step_by(200)
        .find_map(|first| Some((UdpSocket::bind(("0.0.0.0", first)).ok()?, first)))
        .expect("no ports left for this test run")
}

pub async fn eventually(check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "condition not met in time");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
