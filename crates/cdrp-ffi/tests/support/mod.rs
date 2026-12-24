//! Phones on this machine, each with its own data folder, a pretended screen and a pretended
//! owner.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

/// The clipboard of a pretended computer.
#[path = "../../../cdrp-app/tests/support/clipboard.rs"]
mod clipboard;
mod desktop;
pub mod files;

use std::collections::HashMap;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use cdrp_app::{Overview, SessionNews};
use cdrp_application::ports::VideoSink;
use cdrp_domain::EncodedFrame;
use cdrp_presentation::{
    Access, Ask, FileRow, LocalClock, LocalTime, NoteKind, Notice, Person, Rights,
};
use crossdesk_ffi::*;
use tempfile::TempDir;

pub use desktop::Desktop;
use files::{Downloads, TextClipboard};

pub const PASSWORD: &str = "long secret phrase";
pub const ALL_RIGHTS: Rights = Rights {
    hear: true,
    control: true,
    clipboard: true,
    files: true,
};

/// Something that the app does inside a callback.
pub type Action = Box<dyn FnOnce() + Send>;

// ---------------------------------------------------------------- what the phone knows

/// Always the same moment, so that no test depends on the time of day.
pub struct Clock;

impl PhoneClock for Clock {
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

/// The same for the desktop app.
impl LocalClock for Clock {
    fn now(&self) -> u64 {
        PhoneClock::now(self)
    }
    fn local(&self, unix_time: u64) -> LocalTime {
        PhoneClock::local(self, unix_time)
    }
}

pub struct NoFiles;

impl PhoneFiles for NoFiles {
    fn read(&self, _: String) -> Option<Vec<u8>> {
        None
    }
}

#[derive(Default)]
pub struct BrandFolder(HashMap<String, Vec<u8>>);

impl BrandFolder {
    pub fn with(mut self, name: &str, content: &str) -> Self {
        self.0.insert(name.to_owned(), content.as_bytes().to_vec());
        self
    }
}

impl PhoneFiles for BrandFolder {
    fn read(&self, file_name: String) -> Option<Vec<u8>> {
        self.0.get(&file_name).cloned()
    }
}

// ---------------------------------------------------------------- the screen of a phone

/// A screen that changes all the time. A keyframe comes only when it is requested.
#[derive(Default)]
pub struct Camera {
    pub created: AtomicU64,
    pub stopped: AtomicU64,
    /// Frames per second and kbit per second.
    pub settings: Mutex<Option<(u32, u32)>>,
    /// What the app does the next time it is asked to start.
    pub at_start: Mutex<Option<Action>>,
    frames: AtomicU64,
    keyframe_wanted: AtomicBool,
}

struct Pictures(Arc<Camera>);

impl FrameSourceFactory for Pictures {
    fn create(&self) -> Result<Arc<dyn FrameSource>, PhoneError> {
        self.0.created.fetch_add(1, Ordering::SeqCst);
        Ok(self.0.clone())
    }
}

impl FrameSource for Camera {
    fn monitors(&self) -> Vec<FfiMonitor> {
        vec![FfiMonitor {
            id: 0,
            name: "Phone screen".to_owned(),
            width: 1080,
            height: 2400,
            primary: true,
        }]
    }
    fn start(&self, _: u32, max_fps: u32, bitrate_kbps: u32) -> Result<(), PhoneError> {
        let action = self.at_start.lock().unwrap().take();
        if let Some(action) = action {
            action();
        }
        self.update_settings(max_fps, bitrate_kbps);
        Ok(())
    }
    fn next_frame(&self) -> Option<FfiFrame> {
        std::thread::sleep(Duration::from_millis(20));
        Some(FfiFrame {
            data: vec![0, 0, 0, 1, 0x65],
            keyframe: self.keyframe_wanted.swap(false, Ordering::SeqCst),
            width: 1080,
            height: 2400,
            timestamp_us: self.frames.fetch_add(1, Ordering::SeqCst),
        })
    }
    fn request_keyframe(&self) {
        self.keyframe_wanted.store(true, Ordering::SeqCst);
    }
    fn update_settings(&self, max_fps: u32, bitrate_kbps: u32) {
        *self.settings.lock().unwrap() = Some((max_fps, bitrate_kbps));
    }
    fn stop(&self) {
        self.stopped.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
pub struct Input {
    pub done: Mutex<Vec<FfiInputEvent>>,
    pub let_go: Mutex<Vec<FfiInputEvent>>,
}

impl InputSink for Input {
    fn inject(&self, event: FfiInputEvent, _: u32, _: u32) -> Result<(), PhoneError> {
        self.done.lock().unwrap().push(event);
        Ok(())
    }
    fn let_go(&self, release: FfiInputEvent) -> Result<(), PhoneError> {
        self.let_go.lock().unwrap().push(release);
        Ok(())
    }
}

// ---------------------------------------------------------------- the sound of a phone

/// A phone that plays something all the time.
#[derive(Default)]
pub struct Music {
    pub is_recorded: AtomicBool,
    pub started: AtomicU64,
    pub stopped: AtomicU64,
    /// Android does not allow it.
    pub is_refused: AtomicBool,
}

impl SoundSource for Music {
    fn start(&self) -> Result<(), PhoneError> {
        self.started.fetch_add(1, Ordering::SeqCst);
        if self.is_refused.load(Ordering::SeqCst) {
            return Err(refused());
        }
        self.is_recorded.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn next_sound(&self) -> Result<Vec<u8>, PhoneError> {
        std::thread::sleep(Duration::from_millis(10));
        Ok(1000_i16.to_le_bytes().repeat(960))
    }
    fn stop(&self) -> Result<(), PhoneError> {
        self.stopped.fetch_add(1, Ordering::SeqCst);
        self.is_recorded.store(false, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Default)]
pub struct Loudspeaker {
    pub is_open: AtomicBool,
    pub started: AtomicU64,
    /// Something else has it for a moment.
    pub is_taken: AtomicBool,
    pub asked: AtomicU64,
    /// Packets that were not silent.
    heard: AtomicU64,
}

impl Loudspeaker {
    pub fn hears_more(&self) {
        let before = self.heard.load(Ordering::SeqCst);
        wait_until(|| self.heard.load(Ordering::SeqCst) > before);
    }
}

impl SoundOutput for Loudspeaker {
    fn start(&self) -> Result<(), PhoneError> {
        self.started.fetch_add(1, Ordering::SeqCst);
        self.is_open.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn play(&self, sound: Vec<u8>) -> Result<bool, PhoneError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.is_taken.load(Ordering::SeqCst) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(10));
        if sound.starts_with(&1000_i16.to_le_bytes()) {
            self.heard.fetch_add(1, Ordering::SeqCst);
        }
        Ok(true)
    }
    fn stop(&self) -> Result<(), PhoneError> {
        self.is_open.store(false, Ordering::SeqCst);
        Ok(())
    }
}

fn refused() -> PhoneError {
    PhoneError::Failed {
        reason: "not allowed".to_owned(),
    }
}

// ---------------------------------------------------------------- what the app is told

#[derive(Default)]
pub struct Told {
    /// What the app does the next time it hears that something is new.
    pub at_change: Mutex<Option<Action>>,
    asks: Mutex<Vec<Ask>>,
    connected: Mutex<Vec<String>>,
}

impl Told {
    pub fn asks(&self) -> Vec<Ask> {
        self.asks.lock().unwrap().clone()
    }
    /// The titles of the notices.
    pub fn connected(&self) -> Vec<String> {
        self.connected.lock().unwrap().clone()
    }
}

impl AppListener for Told {
    fn changed(&self) {
        let action = self.at_change.lock().unwrap().take();
        if let Some(action) = action {
            action();
        }
    }
    fn file(&self, _: FileRow) {}
}

/// The same for the desktop app.
impl cdrp_app::AppListener for Told {
    fn changed(&self) {}
    fn file(&self, _: &FileRow) {}
}

impl HostScreen for Told {
    fn someone_asks(&self, ask: Ask, _: Notice) {
        self.asks.lock().unwrap().push(ask);
    }
    fn connected(&self, _: Person, notice: Notice) {
        self.connected.lock().unwrap().push(notice.title);
    }
}

/// The page that shows a session.
#[derive(Default)]
pub struct Watching {
    pub frames: AtomicU64,
    pub began_with_keyframe: AtomicBool,
    news: Mutex<Vec<SessionNews>>,
}

impl Watching {
    pub fn news(&self) -> Vec<SessionNews> {
        self.news.lock().unwrap().clone()
    }

    /// Everything that reached the page.
    pub fn heard(&self) -> (u64, usize) {
        (self.frames.load(Ordering::SeqCst), self.news().len())
    }

    pub fn ended(&self) -> Option<NoteKind> {
        self.news().into_iter().find_map(|news| match news {
            SessionNews::Ended(note) => Some(note.kind),
            _ => None,
        })
    }

    fn see(&self, keyframe: bool) {
        if self.frames.fetch_add(1, Ordering::SeqCst) == 0 {
            self.began_with_keyframe.store(keyframe, Ordering::SeqCst);
        }
    }
}

impl SessionScreen for Watching {
    fn on_frame(&self, frame: FfiFrame) {
        self.see(frame.keyframe);
    }
    fn on_news(&self, news: SessionNews) {
        self.news.lock().unwrap().push(news);
    }
}

/// The same for the desktop app.
impl VideoSink for Watching {
    fn on_frame(&self, frame: EncodedFrame) {
        self.see(frame.keyframe);
    }
}

impl cdrp_app::SessionScreen for Watching {
    fn on_news(&self, news: SessionNews) {
        SessionScreen::on_news(self, news);
    }
}

// ---------------------------------------------------------------- the phone

pub struct Phone {
    pub core: Arc<CrossDeskCore>,
    pub appearance: Arc<Appearance>,
    pub told: Arc<Told>,
    pub camera: Arc<Camera>,
    pub input: Arc<Input>,
    pub music: Arc<Music>,
    pub loudspeaker: Arc<Loudspeaker>,
    pub folder: TempDir,
}

impl Phone {
    pub fn new(name: &str) -> Self {
        Self::in_folder(name, tempfile::tempdir().unwrap(), None)
    }

    pub fn with_downloads(name: &str, downloads: &Downloads) -> Self {
        Self::in_folder(name, tempfile::tempdir().unwrap(), Some(downloads))
    }

    /// `folder` can already hold files of an earlier version.
    pub fn in_folder(name: &str, folder: TempDir, downloads: Option<&Downloads>) -> Self {
        let appearance = Appearance::new(Arc::new(NoFiles), Arc::new(Clock));
        let told = Arc::new(Told::default());
        let loudspeaker = Arc::new(Loudspeaker::default());
        let core = CrossDeskCore::new(
            folder.path().display().to_string(),
            name.to_owned(),
            Some(Arc::new(TextClipboard::default())),
            Some(loudspeaker.clone()),
            appearance.clone(),
            told.clone(),
            downloads.map(|downloads| DownloadPlace::Phone {
                downloads: Arc::new(downloads.clone()),
            }),
        )
        .unwrap();
        Self {
            core,
            appearance,
            told,
            camera: Arc::default(),
            input: Arc::default(),
            music: Arc::default(),
            loudspeaker,
            folder,
        }
    }

    /// Closes the app and opens it again.
    pub fn restart(self) -> Self {
        let Self { core, folder, .. } = self;
        drop(core);
        Self::in_folder("Pixel", folder, None)
    }

    /// Its owner allowed Android to share the screen. Nobody can connect yet.
    pub fn prepare(&self, port: u16) {
        self.core.use_port(port.to_string()).unwrap();
        self.core.share_with(
            Arc::new(Pictures(self.camera.clone())),
            self.input.clone(),
            self.music.clone(),
            self.told.clone(),
        );
    }

    /// Lets others connect, and returns the port for that.
    pub fn share(&self, access: Access) -> u16 {
        let port = free_port();
        self.prepare(port);
        let password = access.needs_password().then(|| PASSWORD.to_owned());
        self.core.set_access(access, password, ALL_RIGHTS).unwrap();
        assert!(self.core.is_reachable());
        port
    }

    pub fn connect(&self, port: u16, password: Option<&str>, screen: &Arc<Watching>) -> Connection {
        self.core
            .connect(address(port), password.map(str::to_owned), screen.clone())
            .unwrap()
    }

    pub fn overview(&self) -> Overview {
        let addresses = ["192.168.1.24", "fe80::1%wlan0"].map(str::to_owned);
        self.core.overview(addresses.to_vec())
    }

    /// The line about files on the screen.
    pub fn only_line(&self) -> Option<FileRow> {
        let mut rows = self.overview().files;
        assert!(rows.len() < 2, "{rows:?}");
        rows.pop()
    }

    /// Everything in the folder for received files.
    pub fn received_files(&self) -> Vec<String> {
        let folder = self.overview().settings.download_folder;
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|file| file.unwrap().file_name().display().to_string())
            .collect()
    }
}

pub fn started(connection: Connection) -> Arc<RemoteSession> {
    match connection {
        Connection::Started { session } => session,
        other => panic!("{other:?}"),
    }
}

pub fn address(port: u16) -> String {
    format!("127.0.0.1:{port}")
}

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
/// ports, and shows that by holding the first of them until it ends. The tests of cdrp-app do the
/// same with the same blocks.
fn claim_ports() -> (UdpSocket, u16) {
    (20_000..32_000)
        .step_by(200)
        .find_map(|first| Some((UdpSocket::bind(("0.0.0.0", first)).ok()?, first)))
        .expect("no ports left for this test run")
}

pub fn wait_until(check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "condition not met in time");
        std::thread::sleep(Duration::from_millis(10));
    }
}
