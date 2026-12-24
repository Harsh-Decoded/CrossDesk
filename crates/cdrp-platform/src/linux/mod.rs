//! Linux adapters. Wayland uses the XDG portal + PipeWire; X11 uses GetImage + XTEST.

mod copied_files;
mod live_screen;
mod pipewire_capture;
mod pointer;
mod portal;
mod sound;
mod x11;

use std::sync::Arc;

use cdrp_application::ports::{InputInjector, MediaError, ScreenCapture};

pub(crate) use self::copied_files::{file_clipboard, look_at_text};
use self::pipewire_capture::PortalCapture;
use self::portal::{PortalHub, PortalInput};
pub(crate) use self::sound::{PipeWirePlayer, PipeWireRecorder};
use crate::{CaptureFactory, PlatformConfig, UnsupportedInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionKind {
    Wayland,
    X11,
    Headless,
}

fn session_kind() -> SessionKind {
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    if session_type == "wayland" || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        SessionKind::Wayland
    } else if std::env::var_os("DISPLAY").is_some() {
        SessionKind::X11
    } else {
        SessionKind::Headless
    }
}

pub(crate) fn native_adapters(
    config: &PlatformConfig,
) -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    match session_kind() {
        SessionKind::Wayland => {
            let hub = Arc::new(PortalHub::new(config.data_dir.join("portal_restore_token")));
            let capture_hub = Arc::clone(&hub);
            let capture: CaptureFactory = Arc::new(move |cancel| {
                PortalCapture::open(Arc::clone(&capture_hub), cancel)
                    .map(|c| Box::new(c) as Box<dyn ScreenCapture>)
            });
            Some((capture, Arc::new(PortalInput { hub })))
        }
        SessionKind::X11 => {
            let capture: CaptureFactory =
                Arc::new(|_| x11::X11Capture::new().map(|c| Box::new(c) as Box<dyn ScreenCapture>));
            let input: Arc<dyn InputInjector> = match x11::X11Input::new() {
                Ok(input) => Arc::new(input),
                Err(error) => Arc::new(UnsupportedInput(error.to_string())),
            };
            Some((capture, input))
        }
        SessionKind::Headless => None,
    }
}

/// Explains why native capture is unavailable (for the UI).
pub(crate) fn unavailable_reason() -> Option<MediaError> {
    (session_kind() == SessionKind::Headless).then(|| {
        MediaError::CaptureUnavailable(
            "no graphical session (DISPLAY/WAYLAND_DISPLAY unset)".to_owned(),
        )
    })
}
