//! Windows adapters.

mod capture;
mod gdi_capture;
pub(crate) mod input;
mod secure_desktop;

use std::sync::Arc;

use cdrp_application::ports::{InputInjector, ScreenCapture};

use crate::CaptureFactory;
use crate::fallback_capture::FallbackCapture;

pub use secure_desktop::run_windows_service;

use secure_desktop::{AgentClient, SecureAwareCapture, SecureAwareInput};

/// Normal capture and input, handed to the SYSTEM agent while the sign-in screen or a
/// UAC prompt is showing.
pub(crate) fn native_adapters() -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    let agent = Arc::new(AgentClient::default());
    let capture_agent = Arc::clone(&agent);
    let capture: CaptureFactory = Arc::new(move || {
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
