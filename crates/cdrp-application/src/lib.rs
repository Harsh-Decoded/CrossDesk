//! CrossDesk application layer.
//!
//! Use cases for the host ([`host::HostService`]) and the viewer
//! ([`viewer::ViewerService`]). All outside access goes through [`ports`].

mod clipboard_sync;
mod control;
pub mod copied_files;
mod error;
pub mod host;
mod incoming;
pub mod media_pipeline;
pub mod ports;
mod sharing;
pub mod sound;
mod transfer;
pub mod viewer;

pub use error::SessionError;
/// Tells slow work (connecting, opening the screen) that nobody is waiting for it any more.
pub use tokio_util::sync::CancellationToken;
