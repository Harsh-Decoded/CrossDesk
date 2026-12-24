//! File-based storage adapters.

mod audit;
mod brand_folder;
mod copied_files;
mod downloads;
mod identity_store;
mod json_file;
mod received_files;
mod saved_hosts;
mod settings;
mod trust_store;

use std::path::{Path, PathBuf};

use cdrp_domain::transfer::SafeFileName;

pub use audit::JsonlAuditLog;
pub use brand_folder::BrandFolder;
pub use copied_files::LocalFiles;
pub use downloads::{FolderDownloadStore, open_outgoing_file};
pub use identity_store::{identity_from_bytes, load_or_create_identity};
pub use json_file::write_private;
pub use received_files::{hand_over_received_files, move_received_files};
pub use saved_hosts::{SavedHost, SavedHostStore};
pub use settings::{AppSettings, SettingsStore};
pub use trust_store::JsonTrustStore;

/// Where CrossDesk keeps its files.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub default_downloads: PathBuf,
}

impl AppPaths {
    /// Standard per-user folders for the current OS. Received files go into a folder with the
    /// name of the app.
    pub fn for_current_user(app_name: &str) -> Option<Self> {
        let data_dir = data_folder()?;
        let downloads = directories::UserDirs::new()
            .and_then(|dirs| dirs.download_dir().map(Path::to_path_buf))
            .unwrap_or_else(|| data_dir.join("Downloads"));
        Some(Self {
            data_dir,
            default_downloads: downloads.join(folder_name(app_name)),
        })
    }

    /// Explicit data folder (used by mobile apps and tests).
    pub fn in_folder(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
            default_downloads: data_dir.join("Downloads"),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    pub fn device_key_file(&self) -> PathBuf {
        self.data_dir.join(identity_store::KEY_FILE)
    }

    pub fn trusted_devices_file(&self) -> PathBuf {
        self.data_dir.join("trusted_devices.json")
    }

    pub fn saved_hosts_file(&self) -> PathBuf {
        self.data_dir.join("saved_hosts.json")
    }

    pub fn audit_log_file(&self) -> PathBuf {
        self.data_dir.join("audit.log")
    }
}

/// The data folder of the account this program runs as. It is the same for every brand, so
/// a new brand finds the devices and settings that are already there.
pub fn data_folder() -> Option<PathBuf> {
    let project = directories::ProjectDirs::from("com", "CrossDesk", "CrossDesk")?;
    Some(project.data_dir().to_path_buf())
}

/// The name of a company as a folder name that every system accepts.
fn folder_name(app_name: &str) -> String {
    match SafeFileName::sanitize(app_name) {
        Ok(name) => name.as_str().to_owned(),
        Err(_) => "CrossDesk".to_owned(),
    }
}
