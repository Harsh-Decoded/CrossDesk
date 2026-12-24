//! A computer on this machine, with a mouse pointer that can be hidden.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cdrp_app::{
    App, AppConfig, CancellationToken, Change, FileClipboard, HostPorts, HostScreen, NewPassword,
};
use cdrp_application::ports::{
    InputInjector, MediaError, SystemError, VideoSource, VideoSourceFactory,
};
use cdrp_domain::{EncodedFrame, InputEvent, MonitorInfo, Platform, VideoSettings};
use cdrp_presentation::{Access, Ask, Brand, Notice, Person, Presenter};
use tempfile::TempDir;
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

use super::clipboard::Clipboard;
use super::{ALL_RIGHTS, Clock, PASSWORD, Told, free_port};

pub struct Desktop {
    // Dropped before the runtime, because its connections run there.
    pub app: App,
    pub runtime: Runtime,
    /// Whether the mouse pointer is in the pictures of the newest session.
    pub pointer: Arc<AtomicBool>,
    pub clipboard: Arc<Clipboard>,
    pub folder: TempDir,
}

impl Desktop {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let runtime = Runtime::new().unwrap();
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(Clock));
        let clipboard = Arc::new(Clipboard::default());
        let app = App::open(AppConfig {
            paths: cdrp_storage::AppPaths::in_folder(folder.path()),
            presenter: Arc::new(presenter),
            clipboard: Some(clipboard.clone()),
            file_clipboard: FileClipboard::System(clipboard.clone()),
            downloads: None,
            sound_player: None,
            device_name: Some("Desktop".to_owned()),
            sign_in_service: None,
            listener: Arc::new(Told::default()),
            runtime: runtime.handle().clone(),
        })
        .unwrap();
        Self {
            app,
            runtime,
            pointer: Arc::default(),
            clipboard,
            folder,
        }
    }

    /// Lets others connect with the password, and returns the port for that.
    pub fn share(&self) -> u16 {
        let port = free_port();
        self.app.change(Change::Port(port.to_string())).unwrap();
        self.app.share_with(HostPorts {
            video: Arc::new(Pictures(self.pointer.clone())),
            input: Arc::new(NoInput),
            sound: None,
            screen: Arc::new(Nobody),
        });
        let password = NewPassword {
            password: Zeroizing::new(PASSWORD.to_owned()),
            rights: ALL_RIGHTS,
        };
        self.app
            .set_access(Access::OnlyPassword, Some(password))
            .unwrap();
        port
    }
}

#[derive(Clone)]
struct Pictures(Arc<AtomicBool>);

impl VideoSourceFactory for Pictures {
    fn create(&self, _: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        self.0.store(true, Ordering::SeqCst);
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
        self.0.store(shown, Ordering::SeqCst);
        Ok(())
    }
}

struct NoInput;

impl InputInjector for NoInput {
    fn inject(&self, _: &InputEvent, _: &MonitorInfo) -> Result<(), SystemError> {
        Ok(())
    }
}

struct Nobody;

impl HostScreen for Nobody {
    fn someone_asks(&self, _: &Ask, _: &Notice) {}
    fn connected(&self, _: &Person, _: &Notice) {}
}
