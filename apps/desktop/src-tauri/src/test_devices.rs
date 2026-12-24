//! Devices for tests: real apps on this machine, each with its own data folder and a pretended
//! screen.

use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cdrp_app::{
    Answer, App, AppConfig, AppListener, CancellationToken, Change, Connected, FileClipboard,
    HostPorts, HostScreen, SessionNews, SessionScreen,
};
use cdrp_application::ports::{
    InputInjector, MediaError, SystemError, VideoSink, VideoSource, VideoSourceFactory,
};
use cdrp_domain::{EncodedFrame, InputEvent, MonitorInfo, Platform, VideoSettings};
use cdrp_platform::SystemClock;
use cdrp_presentation::{Access, Ask, Brand, FileRow, Notice, Person, Presenter, Rights};
use cdrp_storage::AppPaths;
use tokio::runtime::Handle;

use crate::goodbyes::Goodbye;

/// One app. Its data folder goes away with it.
pub struct Device {
    pub app: App,
    folder: PathBuf,
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Device {
    pub fn new(name: &str, runtime: Handle) -> Self {
        let folder = std::env::temp_dir().join(format!("crossdesk-test-{}", uuid::Uuid::new_v4()));
        let app = App::open(AppConfig {
            paths: AppPaths::in_folder(&folder),
            presenter: Arc::new(Presenter::new(
                Brand::default(),
                Platform::Linux,
                Arc::new(SystemClock),
            )),
            clipboard: None,
            file_clipboard: FileClipboard::None,
            downloads: None,
            sound_player: None,
            sign_in_service: None,
            device_name: Some(name.to_owned()),
            listener: Arc::new(Nobody),
            runtime,
        })
        .unwrap();
        Self { app, folder }
    }

    /// From now on no setting can be saved: a folder has the name of the file.
    pub fn block_settings_file(&self) {
        let file = self.app.paths().settings_file();
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
    }

    /// Lets others ask to connect, and returns where.
    pub fn open_to_others(&self) -> String {
        let port = free_port();
        self.app.change(Change::Port(port.to_string())).unwrap();
        self.app.share_with(HostPorts {
            video: Arc::new(StillScreen),
            input: Arc::new(Nobody),
            sound: None,
            screen: Arc::new(Nobody),
        });
        self.app.set_access(Access::Ask, None).unwrap();
        format!("127.0.0.1:{port}")
    }

    /// Connects to `host`, where someone says yes.
    pub async fn connect(
        &self,
        host: &Self,
        address: &str,
        screen: Arc<Screen>,
        attempt: &CancellationToken,
    ) -> Connected {
        let allow = Answer {
            allow: true,
            rights: Rights::default(),
            always: false,
        };
        let say_yes = async {
            eventually(|| host.app.overview(&[]).ask.is_some()).await;
            host.app
                .answer(&host.app.overview(&[]).ask.unwrap().id, allow);
        };
        let connecting = self.app.connect(address, None, screen, attempt);
        tokio::join!(connecting, say_yes).0.unwrap()
    }
}

/// A free port below 32768: the system never gives those to other sockets of the tests. Each one is
/// handed out once, because the tests run at the same time.
fn free_port() -> u16 {
    static HANDED_OUT: AtomicU16 = AtomicU16::new(0);
    let first = 20_000 + u16::try_from(std::process::id() % 1_000).unwrap() * 10;
    loop {
        let port = first + HANDED_OUT.fetch_add(1, Ordering::Relaxed);
        if UdpSocket::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
}

pub async fn eventually(check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "condition not met in time");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The window of a session, which remembers what it hears.
#[derive(Default)]
pub struct Screen {
    pub news: Mutex<Vec<SessionNews>>,
    _goodbye: Option<Goodbye>,
}

impl Screen {
    pub fn with(goodbye: Goodbye) -> Self {
        Self {
            _goodbye: Some(goodbye),
            ..Self::default()
        }
    }
}

impl VideoSink for Screen {
    fn on_frame(&self, _: EncodedFrame) {}
}

impl SessionScreen for Screen {
    fn on_news(&self, news: SessionNews) {
        self.news.lock().unwrap().push(news);
    }
}

/// Hears and does nothing.
struct Nobody;

impl AppListener for Nobody {
    fn changed(&self) {}
    fn file(&self, _: &FileRow) {}
}

impl HostScreen for Nobody {
    fn someone_asks(&self, _: &Ask, _: &Notice) {}
    fn connected(&self, _: &Person, _: &Notice) {}
}

impl InputInjector for Nobody {
    fn inject(&self, _: &InputEvent, _: &MonitorInfo) -> Result<(), SystemError> {
        Ok(())
    }
}

/// A screen on which nothing moves.
struct StillScreen;

impl VideoSourceFactory for StillScreen {
    fn create(&self, _: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        Ok(Box::new(Self))
    }
}

impl VideoSource for StillScreen {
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
}
