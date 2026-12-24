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

    /// Lets go of a key or button because control ended, not because the viewer did it.
    /// `release` is the event for that. A phone does a touch only once it is over, so there
    /// the touch must be forgotten instead.
    fn let_go(&self, release: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        self.inject(release, monitor)
    }
}

/// Reads and writes the local clipboard (text only).
pub trait ClipboardPort: Send + Sync {
    /// Never the paths of copied files. Some desktops offer them as text beside the files, and keep
    /// only this text when the file manager is closed. So this is asked once while the files are
    /// there: later the same text can be recognised.
    fn read_text(&self) -> Result<Option<String>, SystemError>;
    fn write_text(&self, text: &str) -> Result<(), SystemError>;
}
