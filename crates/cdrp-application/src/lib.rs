//! CrossDesk application layer.
//!
//! Use cases for the host ([`host::HostService`]) and the viewer
//! ([`viewer::ViewerService`]). All outside access goes through [`ports`].

mod clipboard_sync;
mod control;
mod error;
pub mod host;
pub mod media_pipeline;
pub mod ports;
mod transfer;
pub mod viewer;

pub use error::SessionError;
