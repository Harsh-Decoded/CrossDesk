//! Desktop clipboard (Windows, X11, Wayland) through `arboard`.

use std::sync::Mutex;

use cdrp_application::ports::{ClipboardPort, SystemError};

pub struct DesktopClipboard {
    inner: Mutex<Inner>,
}

struct Inner {
    clipboard: arboard::Clipboard,
    /// GNOME offers copied files as text too: their full paths, which are nobody's business. This
    /// text stays on the clipboard alone when the file manager is closed.
    text_of_files: Option<String>,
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
            inner: Mutex::new(Inner {
                clipboard: arboard::Clipboard::new().map_err(other)?,
                text_of_files: None,
            }),
        })
    }
}

impl ClipboardPort for DesktopClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        let mut inner = self.inner.lock().map_err(other)?;
        #[cfg(target_os = "windows")]
        let found = look_at_text(&mut inner.clipboard)?;
        #[cfg(target_os = "linux")]
        let found = crate::linux::look_at_text(&mut inner.clipboard)?;
        match found {
            // The clipboard can be empty for a moment before the text is there alone.
            Found::Nothing => Ok(None),
            Found::TextOfFiles(text) => {
                inner.text_of_files = Some(text);
                Ok(None)
            }
            Found::Text(text) if inner.text_of_files.as_ref() == Some(&text) => Ok(None),
            Found::Text(text) => {
                inner.text_of_files = None;
                Ok(Some(text))
            }
        }
    }

    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        let mut inner = self.inner.lock().map_err(other)?;
        inner.clipboard.set_text(text).map_err(other)
    }
}

/// What a look at the clipboard has found.
pub(crate) enum Found {
    Nothing,
    Text(String),
    /// Says only which files are on the clipboard.
    TextOfFiles(String),
}

impl Found {
    pub(crate) fn new(text: String, has_files: bool) -> Self {
        if has_files {
            Self::TextOfFiles(text)
        } else {
            Self::Text(text)
        }
    }
}

/// Finds out whether a text belongs to files. An error if nobody knows it now.
pub(crate) fn look_at_text(clipboard: &mut arboard::Clipboard) -> Result<Found, SystemError> {
    let Some(text) = read_text(clipboard)? else {
        return Ok(Found::Nothing);
    };
    // After the text. Otherwise files that are copied in between would let their paths out.
    let has_files = match clipboard.get().file_list() {
        // An empty list names something without a path: a file on a network drive, or a link
        // that a browser copied.
        Ok(files) => !files.is_empty() || !is_link(&text),
        Err(arboard::Error::ContentNotAvailable) => false,
        Err(error) => return Err(other(error)),
    };
    Ok(Found::new(text, has_files))
}

fn is_link(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

pub(crate) fn read_text(clipboard: &mut arboard::Clipboard) -> Result<Option<String>, SystemError> {
    match clipboard.get_text() {
        Ok(text) => Ok(Some(text)),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(error) => Err(other(error)),
    }
}
