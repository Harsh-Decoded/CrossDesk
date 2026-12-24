//! Windows adapters.

mod capture;
mod copied_files;
mod file_time;
mod gdi_capture;
pub(crate) mod input;
mod screen_lock;
mod secure_desktop;
mod sound;

use std::sync::Arc;

use cdrp_application::ports::{InputInjector, ScreenCapture};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use crate::CaptureFactory;
use crate::fallback_capture::FallbackCapture;

pub(crate) use copied_files::file_clipboard;
pub(crate) use file_time::file_time;
pub use secure_desktop::{
    SIGN_IN_HOST_ARGUMENT, SignInAccess, run_windows_service, save_sign_in_access, user_signed_in,
};

pub(crate) use sound::{WasapiPlayer, WasapiRecorder};

use secure_desktop::{AgentInput, SecureAwareCapture, SignInCapture, SignInInput};

/// Call this first in a program that shows or controls the screen, and has no window. On a scaled
/// screen (125 %, 150 %) Windows tells it smaller numbers otherwise, and it clicks beside the
/// target.
pub fn see_real_pixels() {
    // SAFETY: SetProcessDpiAwarenessContext has no preconditions.
    #[allow(unsafe_code)]
    let done = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if let Err(error) = done {
        tracing::warn!(%error, "clicks will miss their target on scaled screens");
    }
}

/// Normal capture, handed to the SYSTEM agent while the sign-in screen or a UAC prompt is
/// showing. Input always goes through the agent, if it is there.
pub(crate) fn native_adapters() -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    let capture: CaptureFactory = Arc::new(|_| {
        let inner = Box::new(FallbackCapture::new(
            Box::new(capture::WindowsCapture::new()),
            Box::new(gdi_capture::GdiScreenCapture::default()),
        ));
        Ok(Box::new(SecureAwareCapture::new(inner)) as Box<dyn ScreenCapture>)
    });
    Some((capture, Arc::new(AgentInput::default())))
}

/// Capture and input for the sign-in screen host (a SYSTEM process, see ADR-013).
pub(crate) fn sign_in_adapters() -> (CaptureFactory, Arc<dyn InputInjector>) {
    let capture: CaptureFactory =
        Arc::new(|_| Ok(Box::new(SignInCapture::default()) as Box<dyn ScreenCapture>));
    (capture, Arc::new(SignInInput))
}
