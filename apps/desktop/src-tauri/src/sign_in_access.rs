//! Windows: others can also connect before anyone signs in. The service that shares the sign-in
//! screen keeps its own copy of the settings (ADR-013), so it is told about every change.

use cdrp_app::{App, Change};

use crate::error::{CommandError, CommandResult};

/// Call after the settings or the devices that come in without asking changed.
pub fn refresh(app: &App) {
    if !app.settings().sign_in_access {
        return;
    }
    if let Err(error) = tell_service(app) {
        tracing::warn!(%error, "the sign-in screen still uses the earlier settings");
    }
}

/// Switches it on or off. Without the service it stays as it was.
pub fn switch(app: &App, on: bool) -> CommandResult<()> {
    let before = app.settings().sign_in_access;
    if on == before {
        return Ok(());
    }
    app.change(Change::SignInAccess(on))?;
    if let Err(error) = tell_service(app) {
        app.change(Change::SignInAccess(before))?;
        return Err(CommandError::failed(
            "Connecting before anyone signs in could not be changed. Try again.",
            error,
        ));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn tell_service(app: &App) -> std::io::Result<()> {
    let paths = app.paths();
    let files = if app.settings().sign_in_access {
        Some(cdrp_platform::SignInFiles {
            settings: std::fs::read(paths.settings_file())?,
            device_key: std::fs::read(paths.device_key_file())?,
            // There is no file until the first device is let in without asking.
            trusted_devices: std::fs::read(paths.trusted_devices_file()).unwrap_or_default(),
        })
    } else {
        None
    };
    cdrp_platform::save_sign_in_access(files).map_err(std::io::Error::other)
}

#[cfg(not(target_os = "windows"))]
fn tell_service(_app: &App) -> std::io::Result<()> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}
