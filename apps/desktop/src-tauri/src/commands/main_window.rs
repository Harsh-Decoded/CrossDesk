//! Commands of the main window.

use std::path::PathBuf;

use cdrp_app::{Answer, App, Change, NewPassword, Overview};
use cdrp_presentation::{Access, Right, Target, Theme, password_problem};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use zeroize::Zeroizing;

use crate::error::{CommandError, CommandResult};
use crate::network::reachable_addresses;
use crate::state::AppState;
use crate::updates::{UpdateState, Updates};

/// Every window follows the chosen theme.
const EVENT_THEME: &str = "theme-changed";
const CANNOT_OPEN: &str = "This could not be opened.";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MainOverview {
    #[serde(flatten)]
    overview: Overview,
    update: UpdateState,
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
        update: updates.state(),
    })
}

/// What came of [`open_session`].
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Opening {
    Opened,
    /// The name does not say for sure which device is meant: the person has to choose one of
    /// these IDs.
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
    Ok(state.app.make_ask(&device_id)?)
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
    right: Right,
    on: bool,
) -> CommandResult<()> {
    Ok(state.app.allow(&session_id, right, on)?)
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
    let work = move || app.state::<AppState>().app.set_access(access, password);
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError::failed("This could not be saved. Try again.", error))?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn change_setting(
    app: AppHandle,
    state: State<'_, AppState>,
    change: Change,
) -> CommandResult<()> {
    if let Change::StartAtSignIn(on) = change {
        return save_start_at_sign_in(&state.app, on, |on| start_at_sign_in(&app, on));
    }
    save(&state.app, change, |theme| {
        let _ = app.emit(EVENT_THEME, theme);
    })
}

/// Saves the choice first, and then tells the system. If one of them fails, both are as before.
fn save_start_at_sign_in(
    app: &App,
    on: bool,
    tell_system: impl FnOnce(bool) -> CommandResult<()>,
) -> CommandResult<()> {
    let before = app.settings().launch_at_startup;
    app.change(Change::StartAtSignIn(on))?;
    tell_system(on).inspect_err(|_| {
        if let Err(error) = app.change(Change::StartAtSignIn(before)) {
            tracing::warn!(%error, "the choice to start at sign-in could not be taken back");
        }
    })
}

/// The windows change their theme only once it is saved, or they would keep one that was refused.
fn save(app: &App, change: Change, show_theme: impl FnOnce(Theme)) -> CommandResult<()> {
    let theme = match change {
        Change::Theme(theme) => Some(theme),
        _ => None,
    };
    app.change(change)?;
    if let Some(theme) = theme {
        show_theme(theme);
    }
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

#[cfg(test)]
mod tests {
    use tokio::runtime::Handle;

    use super::*;
    use crate::test_devices::Device;

    #[tokio::test]
    async fn starting_at_sign_in_changes_in_the_settings_and_in_the_system_or_in_neither() {
        let device = Device::new("Studio workstation", Handle::current());
        let chosen = || device.app.overview(&[]).settings.start_at_sign_in;
        let mut told = Vec::new();
        save_start_at_sign_in(&device.app, true, |on| {
            told.push(on);
            Ok(())
        })
        .unwrap();
        assert!(chosen());

        let refused = save_start_at_sign_in(&device.app, false, |_| {
            Err(CommandError::new("The system says no."))
        });
        assert!(refused.is_err());
        assert!(chosen(), "the system refused, so the choice is as before");

        device.block_settings_file();
        let refused = save_start_at_sign_in(&device.app, false, |on| {
            told.push(on);
            Ok(())
        });
        assert!(refused.is_err());
        assert_eq!(
            told,
            [true],
            "nothing was saved, so the system hears nothing"
        );
    }

    #[tokio::test]
    async fn a_theme_that_could_not_be_saved_is_not_shown() {
        let device = Device::new("Studio workstation", Handle::current());
        let mut shown = Vec::new();
        save(&device.app, Change::Theme(Theme::Dark), |theme| {
            shown.push(theme);
        })
        .unwrap();
        assert_eq!(shown, [Theme::Dark]);

        device.block_settings_file();
        let refused = save(&device.app, Change::Theme(Theme::Light), |theme| {
            shown.push(theme);
        });
        assert!(refused.is_err());
        assert_eq!(shown, [Theme::Dark]);
    }
}
