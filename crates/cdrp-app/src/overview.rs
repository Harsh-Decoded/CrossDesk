//! Everything the screens of an app show, in one value.

use std::net::{IpAddr, SocketAddr};

use cdrp_domain::Platform;
use cdrp_presentation::{
    Access, ActivityLog, Ask, DeviceList, FileRow, Notice, People, Rights, Theme, password_rights,
};
use serde::Serialize;

use crate::App;

/// Lines of the activity log on the screen.
const ACTIVITY_ROWS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThisDevice {
    pub id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    /// "This computer, Linux"
    pub about: String,
    /// Where others on the network reach it: "192.168.1.24:46464", the best one first.
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessState {
    /// What is true now, not only what was chosen.
    pub choice: Access,
    pub password_set: bool,
    /// "With it they see, hear, control and share the clipboard"
    pub password_text: String,
    pub password_rights: Rights,
    pub sign_in_access: bool,
    /// Why others cannot connect, although that was chosen.
    pub problem: Option<Notice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsState {
    pub share_clipboard: bool,
    pub share_files: bool,
    pub share_sound: bool,
    pub download_folder: String,
    pub port: u16,
    pub theme: Theme,
    pub start_at_sign_in: bool,
}

impl App {
    /// `addresses` are the ones of this device, the best one first.
    pub fn overview(&self, addresses: &[IpAddr]) -> Overview {
        let settings = self.settings();
        let book = self.device_book();
        let sessions = self.sessions();
        let password_set = settings.unattended_password.is_some();
        let access = self.access();
        let shared = settings.host_policy().permission_cap();
        Overview {
            here: ThisDevice {
                id: self.device_id(),
                name: settings.device_name.clone(),
                platform: Platform::current().as_str().to_owned(),
                about: self.presenter.about_here(),
                addresses: addresses
                    .iter()
                    .map(|ip| SocketAddr::new(*ip, settings.port).to_string())
                    .collect(),
            },
            access: AccessState {
                choice: access,
                password_set,
                password_text: password_rights(
                    settings.unattended_permissions.intersect(shared),
                    password_set,
                ),
                password_rights: settings.unattended_permissions.into(),
                sign_in_access: settings.sign_in_access,
                problem: self.sharing_problem(),
            },
            ask: self.question(),
            people: self.people_of(&sessions),
            devices: self.presenter.devices(&book, access),
            files: self.files.list(),
            activity: self
                .presenter
                .activity(&self.audit.recent(ACTIVITY_ROWS), &sessions, &book),
            settings: SettingsState {
                share_clipboard: settings.clipboard_enabled,
                share_files: settings.file_transfer_enabled,
                share_sound: settings.sound_enabled,
                download_folder: self.downloads.folder().display().to_string(),
                port: settings.port,
                theme: settings.theme,
                start_at_sign_in: settings.launch_at_startup,
            },
        }
    }
}
