//! Signed updates. The updater refuses any package whose signature does not match the public key
//! in `tauri.conf.json`, so a tampered download is never installed.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::error::{CommandError, CommandResult};
use crate::listeners::Changes;

const LOOK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const NOT_INSTALLED: &str = "The update could not be installed. Try again later.";

/// The newer version, once one was found.
#[derive(Debug, Default)]
pub struct Updates {
    ready: Mutex<Option<String>>,
}

impl Updates {
    pub fn ready(&self) -> Option<String> {
        self.ready
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

async fn look(app: &AppHandle) -> Result<Option<Update>, Error> {
    let update = app.updater()?.check().await?;
    let updates = app.state::<Updates>();
    *updates.ready.lock().unwrap_or_else(PoisonError::into_inner) =
        update.as_ref().map(|update| update.version.clone());
    Ok(update)
}

/// Looks for a newer version now and once a day. Nothing is installed without a click.
pub fn look_every_day(app: AppHandle, changes: Changes) {
    tauri::async_runtime::spawn(async move {
        loop {
            match look(&app).await {
                Ok(Some(_)) => {
                    let _ = changes.send(());
                }
                Ok(None) => {}
                Err(error) => tracing::info!(%error, "no answer about updates"),
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

/// Returns the newer version, if there is one.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> CommandResult<Option<String>> {
    look(&app)
        .await
        .map(|update| update.map(|update| update.version))
        .map_err(|error| {
            CommandError::failed("The update server did not answer. Try again later.", error)
        })
}

/// Downloads the newest version, checks its signature, installs it and starts the app again.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> CommandResult<()> {
    let failed = |error| CommandError::failed(NOT_INSTALLED, error);
    let Some(update) = look(&app).await.map_err(failed)? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(failed)?;
    app.restart()
}
