//! Operating-system adapters (Hexagonal "driven" side).
//!
//! The application asks for a [`HostAdapters`] bundle and never sees which OS API
//! is behind it.

pub mod keymap;

#[cfg(any(target_os = "windows", test))]
mod agent_connection;
#[cfg(any(target_os = "windows", test))]
mod agent_protocol;
#[cfg(any(target_os = "windows", target_os = "linux"))]
mod clipboard;
#[cfg(any(target_os = "windows", target_os = "linux"))]
mod desktop_shell;
#[cfg(any(target_os = "windows", test))]
mod fallback_capture;
#[cfg(any(target_os = "windows", test))]
mod latest_frame;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "windows", test))]
mod pasted_file;
#[cfg(any(target_os = "windows", target_os = "linux"))]
mod system_clock;
#[cfg(any(target_os = "windows", test))]
mod virtual_files;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use agent_protocol::SignInFiles;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub use desktop_shell::{Taskbar, open_web_page, show_in_folder, taskbar};
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub use system_clock::SystemClock;
#[cfg(target_os = "windows")]
pub use windows::{
    SIGN_IN_HOST_ARGUMENT, SignInAccess, run_windows_service, save_sign_in_access, see_real_pixels,
    user_signed_in,
};

use std::path::PathBuf;
use std::sync::Arc;

use cdrp_application::CancellationToken;
use cdrp_application::media_pipeline::CaptureEncodeSource;
use cdrp_application::ports::{
    ClipboardPort, FileClipboardPort, InputInjector, MediaError, ScreenCapture, SoundPlayer,
    SoundRecorder, SystemError, VideoSource, VideoSourceFactory,
};
use cdrp_domain::{InputEvent, MonitorInfo, VideoSettings};
pub use cdrp_media::CodecLibrary;
use cdrp_media::{OpenH264Encoder, TestPatternCapture};

#[derive(Debug, Clone)]
pub struct PlatformConfig {
    /// Folder for platform state (e.g. the Wayland portal restore token).
    pub data_dir: PathBuf,
    /// Share a synthetic test pattern instead of the real screen (demos, CI).
    pub test_pattern: bool,
    /// H.264 library used by the encoder.
    pub codec: CodecLibrary,
}

/// Everything the host side needs from the OS.
pub struct HostAdapters {
    pub video: Arc<dyn VideoSourceFactory>,
    pub input: Arc<dyn InputInjector>,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    /// What this device plays, for others to hear.
    pub sound: Option<Arc<dyn SoundRecorder>>,
    /// Set when native capture is not available and a fallback is used.
    pub warning: Option<String>,
}

impl std::fmt::Debug for HostAdapters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostAdapters")
            .field("warning", &self.warning)
            .finish_non_exhaustive()
    }
}

/// Opens screen capture for one session. The token fires when the viewer has left, so a
/// capture that is still asking the person at the host (Wayland) stops and closes its dialog.
type CaptureFactory =
    Arc<dyn Fn(&CancellationToken) -> Result<Box<dyn ScreenCapture>, MediaError> + Send + Sync>;

/// Builds capture + H.264 encoder pipelines on demand.
struct CaptureVideoFactory {
    capture: CaptureFactory,
    codec: CodecLibrary,
}

impl VideoSourceFactory for CaptureVideoFactory {
    fn create(&self, cancel: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        let capture = (self.capture)(cancel)?;
        self.codec.ensure_ready()?;
        let encoder = OpenH264Encoder::new(&self.codec, VideoSettings::default())?;
        Ok(Box::new(CaptureEncodeSource::new(
            capture,
            Box::new(encoder),
        )))
    }
}

/// Used when input injection cannot work on this machine.
#[derive(Debug)]
struct UnsupportedInput(String);

impl InputInjector for UnsupportedInput {
    fn inject(&self, _event: &InputEvent, _monitor: &MonitorInfo) -> Result<(), SystemError> {
        Err(SystemError::Unsupported(self.0.clone()))
    }
}

fn test_pattern_factory() -> CaptureFactory {
    Arc::new(|_| Ok(Box::new(TestPatternCapture::new(1280, 720)) as Box<dyn ScreenCapture>))
}

/// Picks the right capture and input adapters for this OS and session.
pub fn host_adapters(config: &PlatformConfig) -> HostAdapters {
    let native = if config.test_pattern {
        None
    } else {
        native_adapters(config)
    };
    let (capture, input, warning) = match native {
        Some((capture, input)) => (capture, input, None),
        None => (
            test_pattern_factory(),
            Arc::new(UnsupportedInput(
                "no native input on this session".to_owned(),
            )) as Arc<dyn InputInjector>,
            (!config.test_pattern).then(|| {
                unavailable_reason()
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "screen capture is not supported here".to_owned())
            }),
        ),
    };
    HostAdapters {
        video: Arc::new(CaptureVideoFactory {
            capture,
            codec: config.codec.clone(),
        }),
        input,
        clipboard: clipboard(),
        sound: sound_recorder(),
        warning,
    }
}

/// Capture and input for the Windows sign-in screen host, which runs as SYSTEM while
/// nobody is signed in. It has no clipboard and no sound: there is no user who shares them.
#[cfg(target_os = "windows")]
pub fn sign_in_host_adapters(codec: CodecLibrary) -> HostAdapters {
    let (capture, input) = windows::sign_in_adapters();
    HostAdapters {
        video: Arc::new(CaptureVideoFactory { capture, codec }),
        input,
        clipboard: None,
        sound: None,
        warning: None,
    }
}

#[cfg(target_os = "linux")]
fn native_adapters(config: &PlatformConfig) -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    linux::native_adapters(config)
}

#[cfg(target_os = "windows")]
fn native_adapters(_config: &PlatformConfig) -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    windows::native_adapters()
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn native_adapters(_config: &PlatformConfig) -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    None
}

#[cfg(target_os = "linux")]
fn unavailable_reason() -> Option<MediaError> {
    linux::unavailable_reason()
}

#[cfg(not(target_os = "linux"))]
fn unavailable_reason() -> Option<MediaError> {
    None
}

/// The local clipboard, if this platform has one we can use.
pub fn clipboard() -> Option<Arc<dyn ClipboardPort>> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        match clipboard::DesktopClipboard::new() {
            Ok(clipboard) => return Some(Arc::new(clipboard)),
            Err(error) => tracing::warn!(%error, "clipboard unavailable"),
        }
    }
    None
}

fn sound_recorder() -> Option<Arc<dyn SoundRecorder>> {
    #[cfg(target_os = "linux")]
    return Some(Arc::new(linux::PipeWireRecorder));
    #[cfg(target_os = "windows")]
    return Some(Arc::new(windows::WasapiRecorder));
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    None
}

/// Lets the person at this device hear others, if this platform has a way we can use.
pub fn sound_player() -> Option<Arc<dyn SoundPlayer>> {
    #[cfg(target_os = "linux")]
    return Some(Arc::new(linux::PipeWirePlayer));
    #[cfg(target_os = "windows")]
    return Some(Arc::new(windows::WasapiPlayer));
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    None
}

/// The part of the clipboard for files, if this platform has one we can use.
///
/// `runtime` runs the reading of files that are pasted.
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub fn file_clipboard(runtime: tokio::runtime::Handle) -> Option<Arc<dyn FileClipboardPort>> {
    #[cfg(target_os = "windows")]
    let clipboard = windows::file_clipboard(runtime);
    #[cfg(target_os = "linux")]
    let clipboard = linux::file_clipboard(runtime);
    clipboard
        .inspect_err(|error| tracing::warn!(%error, "files cannot be copied and pasted here"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pattern_adapters_produce_frames() {
        let dir = std::env::temp_dir();
        let adapters = host_adapters(&PlatformConfig {
            data_dir: dir,
            test_pattern: true,
            codec: CodecLibrary::built_in(),
        });
        assert!(adapters.warning.is_none());
        let mut source = adapters.video.create(&CancellationToken::new()).unwrap();
        let monitor = source.monitors().unwrap().remove(0);
        source.start(monitor.id, VideoSettings::default()).unwrap();
        let frame = source.next_frame().unwrap().unwrap();
        assert!(frame.keyframe);
        assert!(
            adapters
                .input
                .inject(&InputEvent::wheel(0, 1).unwrap(), &monitor)
                .is_err()
        );
    }
}
