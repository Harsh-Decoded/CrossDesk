//! Interfaces implemented in Kotlin or Swift, and the Rust adapters that turn them into what the
//! core asks for. How frames travel is in `shared_screen`.

use std::sync::Arc;

use cdrp_app::SessionNews;
use cdrp_application::ports::{ClipboardPort, InputInjector, SystemError, VideoSink};
use cdrp_domain::{EncodedFrame, InputEvent, MonitorInfo};
use cdrp_presentation::{Ask, BrandFiles, FileRow, LocalClock, LocalTime, Notice, Person};
use tokio::runtime::Handle;

use crate::error::PhoneError;
use crate::types::{FfiFrame, FfiInputEvent, FfiMonitor};

// ---------------------------------------------------------------- what the phone knows

/// The brand folder inside the app.
#[uniffi::export(with_foreign)]
pub trait PhoneFiles: Send + Sync {
    /// The content of one file, or nothing if it is not there.
    fn read(&self, file_name: String) -> Option<Vec<u8>>;
}

pub(crate) struct ForeignFiles(pub Arc<dyn PhoneFiles>);

impl BrandFiles for ForeignFiles {
    fn read(&self, file_name: &str) -> Option<Vec<u8>> {
        self.0.read(file_name.to_owned())
    }
}

/// The clock of the phone, in the time zone of its owner.
#[uniffi::export(with_foreign)]
pub trait PhoneClock: Send + Sync {
    /// Seconds since 1970, in UTC.
    fn now(&self) -> u64;
    /// The same moment on the clock on the wall.
    fn local(&self, unix_time: u64) -> LocalTime;
}

pub(crate) struct ForeignClock(pub Arc<dyn PhoneClock>);

impl LocalClock for ForeignClock {
    fn now(&self) -> u64 {
        self.0.now()
    }

    fn local(&self, unix_time: u64) -> LocalTime {
        self.0.local(unix_time)
    }
}

#[uniffi::export(with_foreign)]
pub trait ClipboardBridge: Send + Sync {
    fn read_text(&self) -> Option<String>;
    fn write_text(&self, text: String);
}

pub(crate) struct ForeignClipboard(pub Arc<dyn ClipboardBridge>);

impl ClipboardPort for ForeignClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        Ok(self.0.read_text())
    }

    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        self.0.write_text(text.to_owned());
        Ok(())
    }
}

// ---------------------------------------------------------------- what the app is told

/// Hears that something is new. Every call can come from any thread, also from the one that
/// just called the core. Inside, the core refuses calls that take long, such as `connect`.
#[uniffi::export(with_foreign)]
pub trait AppListener: Send + Sync {
    /// The `Overview` on the screen is out of date.
    fn changed(&self);
    /// A file moved on. This happens often, so it does not count as a change of the overview.
    fn file(&self, row: FileRow);
}

pub(crate) struct ForeignListener {
    pub listener: Arc<dyn AppListener>,
    /// Whichever thread calls, inside it counts as one of the core: see
    /// [`crate::ensure_platform_thread`].
    pub core: Handle,
}

impl cdrp_app::AppListener for ForeignListener {
    fn changed(&self) {
        let _inside = self.core.enter();
        self.listener.changed();
    }

    fn file(&self, row: &FileRow) {
        let _inside = self.core.enter();
        self.listener.file(row.clone());
    }
}

/// Shows one session: its picture and its news.
#[uniffi::export(with_foreign)]
pub trait SessionScreen: Send + Sync {
    /// H.264 Annex-B access unit to decode (MediaCodec / VideoToolbox).
    fn on_frame(&self, frame: FfiFrame);
    fn on_news(&self, news: SessionNews);
}

pub(crate) struct ForeignSessionScreen(pub Arc<dyn SessionScreen>);

impl VideoSink for ForeignSessionScreen {
    fn on_frame(&self, frame: EncodedFrame) {
        self.0.on_frame(frame.into());
    }
}

impl cdrp_app::SessionScreen for ForeignSessionScreen {
    fn on_news(&self, news: SessionNews) {
        self.0.on_news(news);
    }
}

/// What the app does when others connect, beside showing the new overview.
#[uniffi::export(with_foreign)]
pub trait HostScreen: Send + Sync {
    /// Someone waits for `CrossDeskCore.answer`. The question is in the overview until then.
    fn someone_asks(&self, ask: Ask, notice: Notice);
    fn connected(&self, person: Person, notice: Notice);
}

pub(crate) struct ForeignHostScreen(pub Arc<dyn HostScreen>);

impl cdrp_app::HostScreen for ForeignHostScreen {
    fn someone_asks(&self, ask: &Ask, notice: &Notice) {
        self.0.someone_asks(ask.clone(), notice.clone());
    }

    fn connected(&self, person: &Person, notice: &Notice) {
        self.0.connected(person.clone(), notice.clone());
    }
}

// ---------------------------------------------------------------- sharing this screen (Android)

/// Screen frames already encoded by the platform (MediaProjection + MediaCodec).
///
/// However many people watch, one source is used, and its calls come one after the other. They
/// come from a thread of the core, for a moment also after `CrossDeskCore.stopSharing`. Only
/// `start` may throw: an exception anywhere else stops the app.
#[uniffi::export(with_foreign)]
pub trait FrameSource: Send + Sync {
    fn monitors(&self) -> Vec<FfiMonitor>;
    /// Comes again, without a `stop`, for another screen or another frame rate.
    fn start(&self, monitor_id: u32, max_fps: u32, bitrate_kbps: u32) -> Result<(), PhoneError>;
    /// Waits up to one frame interval. `None` means nothing new.
    fn next_frame(&self) -> Option<FfiFrame>;
    fn request_keyframe(&self);
    /// `max_fps` is the one of the last `start`.
    fn update_settings(&self, max_fps: u32, bitrate_kbps: u32);
    fn stop(&self);
}

#[uniffi::export(with_foreign)]
pub trait FrameSourceFactory: Send + Sync {
    /// Called for the first person who watches. The source before it has stopped by then.
    fn create(&self) -> Result<Arc<dyn FrameSource>, PhoneError>;
}

#[uniffi::export(with_foreign)]
pub trait InputSink: Send + Sync {
    fn inject(
        &self,
        event: FfiInputEvent,
        screen_width: u32,
        screen_height: u32,
    ) -> Result<(), PhoneError>;

    /// The person lost control while a button or key was down. `release` is the event that lets
    /// go of it. A touch that is only carried out once it is over must be forgotten.
    fn let_go(&self, release: FfiInputEvent) -> Result<(), PhoneError>;
}

pub(crate) struct ForeignInput(pub Arc<dyn InputSink>);

impl InputInjector for ForeignInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        self.0
            .inject(FfiInputEvent::from(event), monitor.width, monitor.height)
            .map_err(|error| SystemError::Other(error.to_string()))
    }

    fn let_go(&self, release: &InputEvent, _: &MonitorInfo) -> Result<(), SystemError> {
        self.0
            .let_go(FfiInputEvent::from(release))
            .map_err(|error| SystemError::Other(error.to_string()))
    }
}
