//! CrossDesk core for Android (Kotlin) and iOS (Swift), generated with UniFFI.
//!
//! Entry point: [`CrossDeskCore`]. Viewers call `connect`; Android hosts call
//! `start_hosting` with platform implementations of capture, input and consent.

uniffi::setup_scaffolding!();

mod callbacks;
mod core;
mod error;
mod types;
mod viewer;

pub use callbacks::{
    ClipboardBridge, ConsentHandler, FrameSource, FrameSourceFactory, HostListener, InputSink,
    ViewerListener,
};
pub use core::{CrossDeskCore, DiscoveryListener};
pub use error::FfiError;
pub use types::*;
pub use viewer::{ConnectAttempt, RemoteSession};

/// The short device ID people type, for a fingerprint seen on the network (Bonjour TXT "fp").
#[uniffi::export]
pub fn device_id_for_fingerprint(fingerprint: String) -> Option<String> {
    fingerprint
        .parse::<cdrp_domain::DeviceFingerprint>()
        .ok()
        .map(|parsed| parsed.device_id().to_string())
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
