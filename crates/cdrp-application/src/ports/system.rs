//! Input injection and clipboard ports.

use cdrp_domain::{InputEvent, MonitorInfo};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SystemError {
    #[error("not supported on this platform: {0}")]
    Unsupported(String),
    #[error("the user did not allow this action")]
    PermissionDenied,
    #[error("system error: {0}")]
    Other(String),
}

/// Replays remote mouse and keyboard events on the host.
pub trait InputInjector: Send + Sync {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError>;
}

/// Reads and writes the local clipboard (text only).
pub trait ClipboardPort: Send + Sync {
    fn read_text(&self) -> Result<Option<String>, SystemError>;
    fn write_text(&self, text: &str) -> Result<(), SystemError>;
}
