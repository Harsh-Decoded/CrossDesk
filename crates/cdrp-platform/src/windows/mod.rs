//! Windows adapters.

mod capture;
mod gdi_capture;
pub(crate) mod input;
mod secure_desktop;

use std::sync::Arc;

use cdrp_application::ports::{InputInjector, ScreenCapture};

use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use crate::CaptureFactory;
use crate::fallback_capture::FallbackCapture;

pub use secure_desktop::{
    SIGN_IN_HOST_ARGUMENT, SignInAccess, run_windows_service, save_sign_in_access, user_signed_in,
};

use secure_desktop::{
    AgentClient, SecureAwareCapture, SecureAwareInput, SignInCapture, SignInInput,
};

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

/// Normal capture and input, handed to the SYSTEM agent while the sign-in screen or a
/// UAC prompt is showing.
pub(crate) fn native_adapters() -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    let agent = Arc::new(AgentClient::default());
    let capture_agent = Arc::clone(&agent);
    let capture: CaptureFactory = Arc::new(move |_| {
        let inner = Box::new(FallbackCapture::new(
            Box::new(capture::WindowsCapture::new()),
            Box::new(gdi_capture::GdiScreenCapture::default()),
        ));
        Ok(
            Box::new(SecureAwareCapture::new(inner, Arc::clone(&capture_agent)))
                as Box<dyn ScreenCapture>,
        )
    });
    let input = SecureAwareInput::new(Arc::new(input::WindowsInput), agent);
    Some((capture, Arc::new(input)))
}

/// Capture and input for the sign-in screen host (a SYSTEM process, see ADR-013).
pub(crate) fn sign_in_adapters() -> (CaptureFactory, Arc<dyn InputInjector>) {
    let capture: CaptureFactory =
        Arc::new(|_| Ok(Box::new(SignInCapture::default()) as Box<dyn ScreenCapture>));
    (capture, Arc::new(SignInInput))
}
