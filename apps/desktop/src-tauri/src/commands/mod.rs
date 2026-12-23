//! What the pages can call. Rules live in `cdrp-app`; these functions only pass things on.

pub mod main_window;
pub mod session_window;

use std::sync::Arc;

use tauri::{State, WebviewWindow};

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;
use crate::watchdog::Watchdog;

/// Pages call this every second; see [`Watchdog`].
#[tauri::command]
pub fn ui_heartbeat(window: WebviewWindow, watchdog: State<'_, Arc<Watchdog>>) {
    watchdog.beat(&window);
}

/// Takes the line of a file that has arrived, or was stopped, off the screen.
#[tauri::command]
pub fn close_file(state: State<'_, AppState>, file_id: String) {
    state.app.close_file(&file_id);
}

/// Shows a received file in its folder.
#[tauri::command]
pub fn show_file(state: State<'_, AppState>, file_id: String) -> CommandResult<()> {
    let Some(file) = state.app.received_file(&file_id) else {
        return Ok(());
    };
    cdrp_platform::show_in_folder(&file)
        .map_err(|error| CommandError::failed("The folder could not be opened.", error))
}
