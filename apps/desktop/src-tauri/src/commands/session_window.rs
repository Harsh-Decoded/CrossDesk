//! Commands of the window of one session. A window can only reach its own session.

use std::path::PathBuf;
use std::sync::Arc;

use cdrp_app::{ConnectFailure, Connected, SessionNews, send_file, stop_file};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::InputEvent;
use cdrp_presentation::{Note, Quality, RemoteScreen, Target};
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{State, WebviewWindow};
use zeroize::Zeroizing;

use crate::error::{CommandError, CommandResult};
use crate::input::{PageInput, press_together};
use crate::session_view::SessionView;
use crate::state::AppState;

/// The device a window connects to.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTarget {
    id: String,
    name: String,
    /// "windows", "linux", "android", "ios" or "unknown", for the picture.
    platform: &'static str,
    /// What to show while the window connects.
    note: Note,
}

/// How an attempt to connect ended.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Attempt {
    Started(Box<StartedSession>),
    Refused(Box<Note>),
    /// The window was closed, or tries again with a password.
    Cancelled,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedSession {
    session_id: String,
    /// "418 902": the other device shows the same one.
    code: String,
    #[serde(flatten)]
    remote: RemoteScreen,
}

fn session(window: &WebviewWindow, state: &AppState) -> CommandResult<ViewerSession> {
    state
        .windows
        .session(window.label())
        .ok_or_else(|| CommandError::new("That session is over."))
}

#[tauri::command]
pub fn session_target(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> CommandResult<SessionTarget> {
    let target = state
        .windows
        .target(window.label())
        .ok_or_else(|| CommandError::new("This window has nothing to connect to."))?;
    let note = state.app.connecting_note(&target);
    let (id, name, platform) = match state.app.find(&target)? {
        Target::Known {
            id, name, platform, ..
        } => (id, name, platform.as_str()),
        Target::Address(_) | Target::Several(_) => (target.clone(), target, "unknown"),
    };
    Ok(SessionTarget {
        id,
        name,
        platform,
        note,
    })
}

/// Connects the window to its device. Calling it again stops the attempt before, for example to
/// use a password while someone is still being asked.
#[tauri::command]
pub async fn connect(
    window: WebviewWindow,
    state: State<'_, AppState>,
    password: Option<Zeroizing<String>>,
    decode_in_core: bool,
    news: Channel<SessionNews>,
    pictures: Channel<InvokeResponseBody>,
) -> CommandResult<Attempt> {
    let label = window.label();
    let Some((target, attempt)) = state.windows.start_attempt(label) else {
        return Ok(Attempt::Cancelled);
    };
    let screen = SessionView::new(news, pictures, decode_in_core, &state.codec);
    let connected = state
        .app
        .connect(&target, password, Arc::new(screen), &attempt)
        .await;
    Ok(match connected {
        Ok(Connected { session, remote }) => {
            let started = StartedSession {
                session_id: session.session_id().to_string(),
                code: session.short_auth_code().to_owned(),
                remote,
            };
            if state.windows.show_session(label, &attempt, session) {
                Attempt::Started(Box::new(started))
            } else {
                Attempt::Cancelled
            }
        }
        Err(ConnectFailure::Note(note)) => Attempt::Refused(note),
        Err(ConnectFailure::Cancelled) => Attempt::Cancelled,
    })
}

#[tauri::command]
pub fn disconnect(window: WebviewWindow, state: State<'_, AppState>) {
    state.windows.disconnect(window.label());
}

#[tauri::command]
pub fn send_input(
    window: WebviewWindow,
    state: State<'_, AppState>,
    input: PageInput,
) -> CommandResult<()> {
    let event = InputEvent::try_from(input)?;
    session(&window, &state)?.send_input(event);
    Ok(())
}

/// Presses the keys of one entry of the menu "Keys", or a button of the phone.
#[tauri::command]
pub fn press_keys(
    window: WebviewWindow,
    state: State<'_, AppState>,
    codes: Vec<u16>,
) -> CommandResult<()> {
    let session = session(&window, &state)?;
    for event in press_together(&codes)? {
        session.send_input(event);
    }
    Ok(())
}

#[tauri::command]
pub fn set_quality(
    window: WebviewWindow,
    state: State<'_, AppState>,
    quality: Quality,
) -> CommandResult<()> {
    session(&window, &state)?.set_quality(quality.video());
    Ok(())
}

#[tauri::command]
pub fn select_screen(
    window: WebviewWindow,
    state: State<'_, AppState>,
    screen_id: u32,
) -> CommandResult<()> {
    session(&window, &state)?.select_monitor(screen_id);
    Ok(())
}

/// A picture was lost or could not be drawn: ask for a complete one.
#[tauri::command]
pub fn request_keyframe(window: WebviewWindow, state: State<'_, AppState>) -> CommandResult<()> {
    session(&window, &state)?.request_keyframe();
    Ok(())
}

#[tauri::command]
pub fn share_clipboard(
    window: WebviewWindow,
    state: State<'_, AppState>,
    on: bool,
) -> CommandResult<()> {
    session(&window, &state)?.set_clipboard_sync(on);
    Ok(())
}

#[tauri::command]
pub async fn send_file_to_device(
    window: WebviewWindow,
    state: State<'_, AppState>,
    path: PathBuf,
) -> CommandResult<()> {
    let session = session(&window, &state)?;
    Ok(send_file(&session, &path).await?)
}

#[tauri::command]
pub fn stop_session_file(
    window: WebviewWindow,
    state: State<'_, AppState>,
    file_id: String,
) -> CommandResult<()> {
    stop_file(&session(&window, &state)?, &file_id);
    Ok(())
}
