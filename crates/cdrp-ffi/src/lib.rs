//! CrossDesk core for Android (Kotlin) and iOS (Swift), generated with UniFFI.
//!
//! The rules and words live in `cdrp-app` and `cdrp-presentation`; this crate only carries them
//! over. An app creates an [`Appearance`] to draw its first page, then a [`CrossDeskCore`] for
//! everything else, and draws the `Overview` each time [`AppListener::changed`] is called.

uniffi::setup_scaffolding!();

mod appearance;
mod callbacks;
mod core;
mod error;
mod files;
mod shared_screen;
mod sound;
mod types;
mod viewer;

use cdrp_presentation::{LogoShape, LogoStep};

pub use appearance::Appearance;
pub use callbacks::{
    AppListener, ClipboardBridge, FrameSource, FrameSourceFactory, HostScreen, InputSink,
    PhoneClock, PhoneFiles, SessionScreen,
};
pub use core::CrossDeskCore;
pub use error::{FfiError, PhoneError};
pub use files::{
    ChosenContents, ChosenFile, DownloadPlace, PhoneDownload, PhoneDownloads, PhoneFolder,
};
pub use sound::{SoundOutput, SoundSource};
pub use types::{Announcement, FfiFrame, FfiInputEvent, FfiMonitor, FfiMouseButton, Found};
pub use viewer::{Connection, RemoteSession};

/// The steps of an SVG path, for the icons of an app that cannot read one (iOS). Empty if the path
/// is not written correctly.
#[uniffi::export]
pub fn path_steps(data: String) -> Vec<LogoStep> {
    LogoShape::from_path_data(&data).map_or_else(|_| Vec::new(), |shape| shape.steps)
}

/// Calls that take long must come from a thread of the app. Inside a callback they would hold up
/// the core, or wait for themselves.
fn ensure_platform_thread() -> Result<(), FfiError> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(FfiError::Invalid(
            "Call this from a background thread, not from a CrossDesk callback.".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_read_step_by_step() {
        assert_eq!(path_steps("M8 5l5 5l-5 5".to_owned()).len(), 3);
        assert!(path_steps("no path".to_owned()).is_empty());
    }
}
