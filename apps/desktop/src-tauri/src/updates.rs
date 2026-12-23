//! Signed updates. The updater refuses any package whose signature does not match the public key
//! in `tauri.conf.json`, so a tampered download is never installed.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::error::{CommandError, CommandResult};
use crate::listeners::Changes;
use crate::state::AppState;

const LOOK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const NOT_INSTALLED: &str = "The update could not be installed. Try again later.";

/// What is known about a newer version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum UpdateState {
    /// Nobody has looked yet, or the update server did not answer the last time.
    #[default]
    Unknown,
    UpToDate,
    /// This version can be installed.
    Ready(String),
}

/// What the looks at the update server have found.
#[derive(Debug, Default)]
pub struct Updates {
    state: Mutex<UpdateState>,
}

impl Updates {
    pub fn state(&self) -> UpdateState {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `newer` is the version that the server offers, if this one is not the newest.
    fn found(&self, newer: Option<String>) {
        self.set(newer.map_or(UpdateState::UpToDate, UpdateState::Ready));
    }

    /// A version that was found before is still there. Otherwise nothing is known any more.
    fn no_answer(&self) {
        if self.state() == UpdateState::UpToDate {
            self.set(UpdateState::Unknown);
        }
    }

    fn set(&self, state: UpdateState) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }
}

async fn look(app: &AppHandle) -> Result<Option<Update>, Error> {
    let updates = app.state::<Updates>();
    let answer = ask_server(app).await;
    match &answer {
        Ok(newer) => updates.found(newer.as_ref().map(|update| update.version.clone())),
        Err(_) => updates.no_answer(),
    }
    answer
}

async fn ask_server(app: &AppHandle) -> Result<Option<Update>, Error> {
    let ending = app.clone();
    app.updater_builder()
        .on_before_exit(move || before_windows_installer(&ending))
        .build()?
        .check()
        .await
}

/// On Windows the updater starts the installer and ends the process by itself, right after this.
fn before_windows_installer(app: &AppHandle) {
    // It waits for the other devices, and it runs where the async work of the app runs.
    tokio::task::block_in_place(|| app.state::<AppState>().quit());
    // What the updater does at this moment if nobody else asks for it.
    app.cleanup_before_exit();
}

/// Looks for a newer version now and once a day. Nothing is installed without a click.
pub fn look_every_day(app: AppHandle, changes: Changes) {
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(error) = look(&app).await {
                tracing::info!(%error, "no answer about updates");
            }
            let _ = changes.send(());
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

/// Looks for a newer version now. The overview tells what was found.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> CommandResult<()> {
    look(&app).await.map(|_| ()).map_err(|error| {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_to_date_only_after_an_answer() {
        let updates = Updates::default();
        assert_eq!(updates.state(), UpdateState::Unknown);
        updates.no_answer();
        assert_eq!(updates.state(), UpdateState::Unknown);
        updates.found(None);
        assert_eq!(updates.state(), UpdateState::UpToDate);
        updates.no_answer();
        assert_eq!(updates.state(), UpdateState::Unknown);
    }

    #[test]
    fn a_found_version_stays_ready_without_an_answer() {
        let updates = Updates::default();
        updates.found(Some("1.4.0".to_owned()));
        updates.no_answer();
        assert_eq!(updates.state(), UpdateState::Ready("1.4.0".to_owned()));
    }

    #[test]
    fn the_page_reads_the_state_by_its_kind() {
        let json = |state| serde_json::to_value(state).unwrap();
        assert_eq!(
            json(UpdateState::UpToDate),
            serde_json::json!({ "kind": "upToDate" })
        );
        assert_eq!(
            json(UpdateState::Ready("1.4.0".to_owned())),
            serde_json::json!({ "kind": "ready", "value": "1.4.0" })
        );
    }
}
