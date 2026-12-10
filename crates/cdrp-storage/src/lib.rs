//! File-based storage adapters.

mod audit;
mod downloads;
mod identity_store;
mod json_file;
mod saved_hosts;
mod settings;
mod trust_store;

use std::path::{Path, PathBuf};

pub use audit::{AuditRecord, JsonlAuditLog};
pub use downloads::{FolderDownloadStore, open_outgoing_file};
pub use identity_store::{identity_from_bytes, load_or_create_identity};
pub use json_file::write_private;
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
    /// Standard per-user folders for the current OS.
    pub fn for_current_user() -> Option<Self> {
        let project = directories::ProjectDirs::from("com", "CrossDesk", "CrossDesk")?;
        let downloads = directories::UserDirs::new()
            .and_then(|dirs| dirs.download_dir().map(Path::to_path_buf))
            .unwrap_or_else(|| project.data_dir().join("Downloads"));
        Some(Self {
            data_dir: project.data_dir().to_path_buf(),
            default_downloads: downloads.join("CrossDesk"),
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
