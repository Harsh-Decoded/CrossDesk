//! Files on their way.

use cdrp_presentation::{FileAction, FileRow};

/// A file on its way to or from this device.
#[uniffi::remote(Record)]
pub struct FileRow {
    pub id: String,
    pub session_id: String,
    pub name: String,
    /// "Coming in, 31 of 48 MB"
    pub note: String,
    /// What the person has to know meanwhile, on a line of its own.
    pub hint: Option<String>,
    /// It is still on its way.
    pub busy: bool,
    /// How much of it is done, from 0 to 100.
    pub percent: u8,
    pub action: FileAction,
    /// "Cancel", "Show", "Paste", "Save" or "Close"
    pub action_label: String,
    /// Where received files were saved. Of a folder, only the folder itself.
    pub paths: Vec<String>,
    pub problem: bool,
    /// The line goes away by itself.
    pub over: bool,
}

/// What the button beside a file does.
#[uniffi::remote(Enum)]
pub enum FileAction {
    Cancel,
    /// Open the folder it was saved in.
    Show,
    /// `RemoteSession.pasteFiles`
    Paste,
    /// `RemoteSession.saveFiles`
    Save,
    /// Take the line away.
    Close,
}
