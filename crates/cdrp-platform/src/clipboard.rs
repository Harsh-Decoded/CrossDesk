//! Desktop clipboard (Windows, X11, Wayland) through `arboard`.

use std::sync::Mutex;

use cdrp_application::ports::{ClipboardPort, SystemError};

pub struct DesktopClipboard {
    inner: Mutex<arboard::Clipboard>,
}

impl std::fmt::Debug for DesktopClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesktopClipboard").finish_non_exhaustive()
    }
}

fn other(error: impl std::fmt::Display) -> SystemError {
    SystemError::Other(error.to_string())
}

impl DesktopClipboard {
    pub fn new() -> Result<Self, SystemError> {
        Ok(Self {
            inner: Mutex::new(arboard::Clipboard::new().map_err(other)?),
        })
    }
}

impl ClipboardPort for DesktopClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        let mut clipboard = self.inner.lock().map_err(other)?;
        match clipboard.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(other(error)),
        }
    }

    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        let mut clipboard = self.inner.lock().map_err(other)?;
        clipboard.set_text(text).map_err(other)
    }
}
