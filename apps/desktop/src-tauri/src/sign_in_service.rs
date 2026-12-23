//! Windows: the CrossDesk service, which can let people in before anyone signs in (ADR-013).

use std::sync::Arc;

use cdrp_app::SignInService;

#[cfg(target_os = "windows")]
pub fn sign_in_service() -> Option<Arc<dyn SignInService>> {
    Some(Arc::new(windows::CrossDeskService))
}

#[cfg(not(target_os = "windows"))]
pub fn sign_in_service() -> Option<Arc<dyn SignInService>> {
    None
}

#[cfg(target_os = "windows")]
mod windows {
    use std::io;

    use cdrp_app::SignInService;
    use cdrp_platform::{SignInFiles, save_sign_in_access};
    use cdrp_storage::AppPaths;

    pub struct CrossDeskService;

    impl SignInService for CrossDeskService {
        fn copy(&self, files: &AppPaths) -> io::Result<()> {
            let files = SignInFiles {
                settings: std::fs::read(files.settings_file())?,
                device_key: std::fs::read(files.device_key_file())?,
                // There is no file until the first device is let in without asking.
                trusted_devices: std::fs::read(files.trusted_devices_file()).unwrap_or_default(),
            };
            save_sign_in_access(Some(files)).map_err(io::Error::other)
        }

        fn delete_copies(&self) -> io::Result<()> {
            save_sign_in_access(None).map_err(io::Error::other)
        }
    }
}
