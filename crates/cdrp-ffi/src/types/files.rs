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
    /// It is still on its way.
    pub busy: bool,
    /// How much of it is done, from 0 to 100.
    pub percent: u8,
    pub action: FileAction,
    /// "Cancel", "Show" or "Close"
    pub action_label: String,
    /// Where a received file was saved.
    pub path: Option<String>,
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
    /// Take the line away.
    Close,
}
