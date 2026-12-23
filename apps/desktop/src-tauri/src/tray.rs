//! The tray icon: turns amber while someone is connected, and its menu ends their sessions.

use std::sync::{Mutex, PoisonError};

use cdrp_platform::{Taskbar, taskbar};
use cdrp_presentation::TrayMenu;
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::state::AppState;
use crate::tray_icon;
use crate::windows::reveal_main_window;

const TRAY_ID: &str = "main";

const COPY_ID: &str = "copy-id";
/// Followed by the ID of the session.
const END: &str = "end:";
const END_ALL: &str = "end-all";
const OPEN: &str = "open";
const QUIT: &str = "quit";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Contents {
    menu: TrayMenu,
    people: usize,
    taskbar: Taskbar,
}

impl Contents {
    fn now(state: &AppState) -> Self {
        let own_id = state.app.is_reachable().then(|| state.app.device_id());
        let people = state.app.people();
        Self {
            menu: state.app.presenter().tray_menu(own_id.as_deref(), &people),
            people: people.persons.len(),
            taskbar: taskbar(),
        }
    }
}

/// What the tray shows now, so that it is only drawn again when something changed.
#[derive(Debug, Default)]
pub struct Tray {
    shown: Mutex<Option<Contents>>,
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Tray::default());
    TrayIconBuilder::with_id(TRAY_ID)
        .on_menu_event(|app, event| on_click(app, event.id.as_ref()))
        .build(app)?;
    refresh(app);
    Ok(())
}

fn on_click(app: &AppHandle, entry: &str) {
    let state = app.state::<AppState>();
    match entry {
        COPY_ID => {
            let copied = state
                .app
                .clipboard()
                .map(|clipboard| clipboard.write_text(&state.app.device_id()));
            if let Some(Err(error)) = copied {
                tracing::warn!(%error, "the ID could not be copied");
            }
        }
        END_ALL => state.app.end_everyone(),
        OPEN => reveal_main_window(app),
        QUIT => {
            state.app.stop_sharing();
            app.exit(0);
        }
        _ => {
            if let Some(session_id) = entry.strip_prefix(END) {
                // Fails if the person left just now.
                let _ = state.app.end_person(session_id);
            }
        }
    }
}

/// Draws the tray again if something changed.
pub fn refresh(app: &AppHandle) {
    let (Some(state), Some(tray)) = (app.try_state::<AppState>(), app.try_state::<Tray>()) else {
        return;
    };
    let now = Contents::now(&state);
    let shown = || tray.shown.lock().unwrap_or_else(PoisonError::into_inner);
    if shown().as_ref() == Some(&now) {
        return;
    }
    match draw(app, &state, &now) {
        Ok(()) => *shown() = Some(now),
        // It does not count as shown, so the next refresh tries again.
        Err(error) => tracing::warn!(%error, "the tray icon could not be changed"),
    }
}

fn draw(app: &AppHandle, state: &AppState, contents: &Contents) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    let logo = state.app.presenter().brand().logo.as_ref();
    let icon = tray_icon::draw(contents.people, logo, contents.taskbar);
    tray.set_icon(Some(icon))?;
    tray.set_tooltip(Some(&contents.menu.tooltip))?;
    tray.set_menu(Some(menu(app, &contents.menu)?))
}

fn menu(app: &AppHandle, entries: &TrayMenu) -> tauri::Result<Menu<Wry>> {
    let mut menu = MenuBuilder::new(app);
    if let Some(copy_id) = &entries.copy_id {
        menu = menu.text(COPY_ID, label(copy_id)).separator();
    }
    for person in &entries.end {
        let id = format!("{END}{}", person.session_id);
        menu = menu.text(id, label(&person.label));
    }
    if let Some(end_all) = &entries.end_all {
        menu = menu.text(END_ALL, label(end_all));
    }
    if !entries.end.is_empty() {
        menu = menu.separator();
    }
    menu.text(OPEN, label(&entries.open))
        .text(QUIT, label(&entries.quit))
        .build()
}

/// The text of a menu entry. A menu takes "&" as the mark of a shortcut letter and leaves it out,
/// so a real one, as in "R&D laptop", must be written twice. Every entry needs this.
fn label(text: &str) -> String {
    text.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::label;

    #[test]
    fn names_with_an_ampersand_stay_whole() {
        assert_eq!(
            label("End session with R&D laptop"),
            "End session with R&&D laptop"
        );
        assert_eq!(label("Open Marrow & Tide"), "Open Marrow && Tide");
        assert_eq!(label("A && B"), "A &&&& B");
        assert_eq!(label("Quit"), "Quit");
    }
}
