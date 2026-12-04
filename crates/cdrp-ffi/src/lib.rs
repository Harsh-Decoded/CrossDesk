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
pub use viewer::RemoteSession;
