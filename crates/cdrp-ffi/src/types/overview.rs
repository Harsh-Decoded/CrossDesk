//! Everything the pages of the app show, in one value.

use cdrp_app::{AccessState, Overview, SettingsState, ThisDevice};
use cdrp_presentation::{
    Access, ActivityLog, Ask, DeviceList, FileRow, Notice, People, Rights, Theme,
};

#[uniffi::remote(Record)]
pub struct Overview {
    pub here: ThisDevice,
    pub access: AccessState,
    /// Someone waits for an answer.
    pub ask: Option<Ask>,
    pub people: People,
    pub devices: DeviceList,
    /// Files on their way in every session, to and from this device.
    pub files: Vec<FileRow>,
    pub activity: ActivityLog,
    pub settings: SettingsState,
}

#[uniffi::remote(Record)]
pub struct ThisDevice {
    pub id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    /// "This phone, Android"
    pub about: String,
    /// Where others on the network reach it: "192.168.1.24:46464", the best one first.
    pub addresses: Vec<String>,
}

#[uniffi::remote(Record)]
pub struct AccessState {
    /// What is true now, not only what was chosen.
    pub choice: Access,
    pub password_set: bool,
    /// "With it they see, control and share the clipboard"
    pub password_text: String,
    pub password_rights: Rights,
    /// Windows only.
    pub sign_in_access: bool,
    /// Why others cannot connect, although that was chosen.
    pub problem: Option<Notice>,
}

#[uniffi::remote(Record)]
pub struct SettingsState {
    pub share_clipboard: bool,
    pub share_files: bool,
    pub share_sound: bool,
    pub download_folder: String,
    pub port: u16,
    pub theme: Theme,
    /// Computers only.
    pub start_at_sign_in: bool,
}
