//! Signed self-updates. The updater refuses any package whose signature does not match the
//! public key in `tauri.conf.json`, so a tampered download is never installed.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

use crate::error::{CommandError, CommandResult};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDto {
    pub version: String,
    pub notes: Option<String>,
}

fn unavailable(error: impl std::fmt::Display) -> CommandError {
    tracing::warn!(%error, "update check failed");
    CommandError::Failed("Could not reach the update server. Try again later.".to_owned())
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> CommandResult<Option<UpdateDto>> {
    let update = app
        .updater()
        .map_err(unavailable)?
        .check()
        .await
        .map_err(unavailable)?;
    Ok(update.map(|update| UpdateDto {
        version: update.version,
        notes: update.body,
    }))
}

/// Downloads, verifies and installs the latest version, then restarts the app.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> CommandResult<()> {
    let update = app
        .updater()
        .map_err(unavailable)?
        .check()
        .await
        .map_err(unavailable)?
        .ok_or_else(|| CommandError::Invalid("CrossDesk is already up to date.".to_owned()))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| {
            tracing::warn!(%error, "update install failed");
            CommandError::Failed(
                "The update could not be installed. Its signature may be invalid.".to_owned(),
            )
        })?;
    app.restart()
}
