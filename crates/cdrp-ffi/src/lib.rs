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
mod shared_screen;
mod types;
mod viewer;

pub use appearance::Appearance;
pub use callbacks::{
    AppListener, ClipboardBridge, FrameSource, FrameSourceFactory, HostScreen, InputSink,
    PhoneClock, PhoneFiles, SessionScreen,
};
pub use core::CrossDeskCore;
pub use error::{FfiError, PhoneError};
pub use types::{Announcement, FfiFrame, FfiInputEvent, FfiMonitor, FfiMouseButton, Found};
pub use viewer::{Connection, RemoteSession};

/// The short device ID people type, for a fingerprint seen on the network (Bonjour TXT "fp").
#[uniffi::export]
pub fn device_id_for_fingerprint(fingerprint: String) -> Option<String> {
    fingerprint
        .parse::<cdrp_domain::DeviceFingerprint>()
        .ok()
        .map(|parsed| parsed.device_id().to_string())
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
    fn device_id_comes_from_a_valid_fingerprint_only() {
        assert!(device_id_for_fingerprint("not hex".to_owned()).is_none());
        let id = device_id_for_fingerprint("ab".repeat(32)).unwrap();
        assert_eq!(id.len(), 14);
    }
}
