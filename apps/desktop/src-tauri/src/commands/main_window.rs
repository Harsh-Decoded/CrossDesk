//! Commands of the main window.

use std::path::PathBuf;

use cdrp_app::{Answer, Change, NewPassword, Overview};
use cdrp_presentation::{Access, Rights, Target, password_problem};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use zeroize::Zeroizing;

use crate::error::{CommandError, CommandResult};
use crate::network::reachable_addresses;
use crate::sign_in_access;
use crate::state::AppState;
use crate::updates::Updates;

/// Every window follows the chosen theme.
const EVENT_THEME: &str = "theme-changed";
const CANNOT_OPEN: &str = "This could not be opened.";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MainOverview {
    #[serde(flatten)]
    overview: Overview,
    /// A newer version that can be installed.
    update: Option<String>,
}

#[tauri::command]
pub async fn get_overview(
    app: AppHandle,
    state: State<'_, AppState>,
    updates: State<'_, Updates>,
) -> CommandResult<MainOverview> {
    let mut overview = state.app.overview(&reachable_addresses());
    // What the system will really do at sign-in, not only what was chosen here.
    if let Ok(starts) = app.autolaunch().is_enabled() {
        overview.settings.start_at_sign_in = starts;
    }
    Ok(MainOverview {
        overview,
        update: updates.ready(),
    })
}

/// What came of [`open_session`].
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Opening {
    Opened,
    /// Several devices have this name: the person has to choose one of these IDs.
    Several(Vec<String>),
}

/// Opens a window that connects to a listed device, or to a typed ID, name or address.
#[tauri::command]
pub async fn open_session(
    app: AppHandle,
    state: State<'_, AppState>,
    target: String,
) -> CommandResult<Opening> {
    let (target, name) = match state.app.find(&target)? {
        Target::Known { id, name, .. } => (id, name),
        Target::Address(address) => (address.clone(), address),
        Target::Several(ids) => return Ok(Opening::Several(ids)),
    };
    let company = &state.app.presenter().brand().name;
    state
        .windows
        .open(&app, target, &format!("{name} - {company}"))
        .map_err(|error| CommandError::failed(CANNOT_OPEN, error))?;
    Ok(Opening::Opened)
}

#[tauri::command]
pub fn forget_device(state: State<'_, AppState>, device_id: String) -> CommandResult<()> {
    Ok(state.app.forget(&device_id)?)
}

/// The device is asked for again from now on.
#[tauri::command]
pub fn make_ask(state: State<'_, AppState>, device_id: String) -> CommandResult<()> {
    state.app.make_ask(&device_id)?;
    sign_in_access::refresh(&state.app);
    Ok(())
}

// ---------------------------------------------------------------- people who connect

#[tauri::command]
pub fn answer_ask(state: State<'_, AppState>, id: String, answer: Answer) {
    state.app.answer(&id, answer);
}

#[tauri::command]
pub fn allow_person(
    state: State<'_, AppState>,
    session_id: String,
    rights: Rights,
) -> CommandResult<()> {
    Ok(state.app.allow(&session_id, rights)?)
}

#[tauri::command]
pub fn end_person(state: State<'_, AppState>, session_id: String) -> CommandResult<()> {
    Ok(state.app.end_person(&session_id)?)
}

#[tauri::command]
pub fn end_everyone(state: State<'_, AppState>) {
    state.app.end_everyone();
}

#[tauri::command]
pub async fn send_file_to_person(
    state: State<'_, AppState>,
    session_id: String,
    path: PathBuf,
) -> CommandResult<()> {
    Ok(state.app.send_to_person(&session_id, &path).await?)
}

#[tauri::command]
pub fn stop_file(state: State<'_, AppState>, file_id: String) {
    state.app.stop_file(&file_id);
}

// ---------------------------------------------------------------- settings

/// What is wrong with a new password, or nothing.
#[tauri::command]
pub fn check_password(
    password: Zeroizing<String>,
    repeated: Zeroizing<String>,
) -> Option<&'static str> {
    password_problem(&password, &repeated)
}

#[tauri::command]
pub async fn set_access(
    app: AppHandle,
    access: Access,
    password: Option<NewPassword>,
) -> CommandResult<()> {
    // Making a password hard to guess takes a while.
    let work = move || {
        let state = app.state::<AppState>();
        state.app.set_access(access, password)?;
        sign_in_access::refresh(&state.app);
        Ok(())
    };
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError::failed("This could not be saved. Try again.", error))?
}

#[tauri::command]
pub async fn change_setting(
    app: AppHandle,
    state: State<'_, AppState>,
    change: Change,
) -> CommandResult<()> {
    match &change {
        Change::SignInAccess(on) => return sign_in_access::switch(&state.app, *on),
        Change::StartAtSignIn(on) => start_at_sign_in(&app, *on)?,
        Change::Theme(theme) => {
            let _ = app.emit(EVENT_THEME, theme);
        }
        _ => {}
    }
    state.app.change(change)?;
    sign_in_access::refresh(&state.app);
    Ok(())
}

fn start_at_sign_in(app: &AppHandle, on: bool) -> CommandResult<()> {
    let autostart = app.autolaunch();
    if autostart.is_enabled().ok() == Some(on) {
        return Ok(());
    }
    if on {
        autostart.enable()
    } else {
        autostart.disable()
    }
    .map_err(|error| CommandError::failed("This could not be saved. Try again.", error))
}

/// Opens the privacy policy of the company in the browser.
#[tauri::command]
pub fn open_privacy(state: State<'_, AppState>) -> CommandResult<()> {
    let Some(address) = &state.app.presenter().brand().privacy else {
        return Ok(());
    };
    cdrp_platform::open_web_page(address).map_err(|error| CommandError::failed(CANNOT_OPEN, error))
}
