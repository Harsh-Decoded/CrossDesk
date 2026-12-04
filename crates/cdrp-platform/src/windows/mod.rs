//! Windows adapters.

mod capture;
mod input;

use std::sync::Arc;

use cdrp_application::ports::{InputInjector, ScreenCapture};

use crate::CaptureFactory;

pub(crate) fn native_adapters() -> Option<(CaptureFactory, Arc<dyn InputInjector>)> {
    let capture: CaptureFactory =
        Arc::new(|| Ok(Box::new(capture::WindowsCapture::new()) as Box<dyn ScreenCapture>));
    Some((capture, Arc::new(input::WindowsInput)))
}
