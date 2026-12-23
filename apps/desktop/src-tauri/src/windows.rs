//! Each session gets its own window. This module opens those windows and remembers what each one
//! is connected to, so that closing a window ends its session.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use cdrp_app::CancellationToken;
use cdrp_application::viewer::ViewerSession;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW: &str = "main";
const SESSION_PREFIX: &str = "session-";

/// Brings the main window to the front, for example when someone asks to connect.
pub fn reveal_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[derive(Debug)]
struct SessionWindow {
    /// The ID or address of the other device.
    target: String,
    /// Stops the newest attempt to connect, and silences its session.
    attempt: CancellationToken,
    session: Option<ViewerSession>,
}

impl SessionWindow {
    fn stop(&mut self) {
        self.attempt.cancel();
        if let Some(session) = self.session.take() {
            session.disconnect();
        }
    }
}

#[derive(Debug, Default)]
pub struct SessionWindows {
    windows: Mutex<HashMap<String, SessionWindow>>,
}

impl SessionWindows {
    /// Opens a window for the device `target`. Its page connects as soon as it has loaded.
    pub fn open(&self, app: &AppHandle, target: String, title: &str) -> tauri::Result<()> {
        let label = format!("{SESSION_PREFIX}{}", uuid::Uuid::new_v4().simple());
        self.add(&label, target);
        let opened = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
            .title(title)
            .inner_size(1280.0, 800.0)
            .min_inner_size(640.0, 420.0)
            .decorations(false)
            .center()
            .build();
        if opened.is_err() {
            self.close(&label);
        }
        opened.map(|_| ())
    }

    fn all(&self) -> MutexGuard<'_, HashMap<String, SessionWindow>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, label: &str, target: String) {
        self.all().insert(
            label.to_owned(),
            SessionWindow {
                target,
                attempt: CancellationToken::new(),
                session: None,
            },
        );
    }

    pub fn target(&self, label: &str) -> Option<String> {
        self.all().get(label).map(|window| window.target.clone())
    }

    /// Starts to connect the window again. This stops what it did before.
    pub fn start_attempt(&self, label: &str) -> Option<(String, CancellationToken)> {
        let mut windows = self.all();
        let window = windows.get_mut(label)?;
        window.stop();
        window.attempt = CancellationToken::new();
        Some((window.target.clone(), window.attempt.clone()))
    }

    /// Returns `false`, and ends the session, if the window no longer waits for it.
    pub fn show_session(
        &self,
        label: &str,
        attempt: &CancellationToken,
        session: ViewerSession,
    ) -> bool {
        let mut windows = self.all();
        match windows.get_mut(label) {
            Some(window) if !attempt.is_cancelled() => {
                window.session = Some(session);
                true
            }
            _ => {
                session.disconnect();
                false
            }
        }
    }

    pub fn session(&self, label: &str) -> Option<ViewerSession> {
        self.all().get(label)?.session.clone()
    }

    /// Ends the session of a window. The window itself stays, with a message.
    pub fn disconnect(&self, label: &str) {
        if let Some(session) = self.session(label) {
            session.disconnect();
        }
    }

    /// Forgets a closed window. Closing it while it connects also closes the question on the other
    /// device.
    pub fn close(&self, label: &str) {
        if let Some(mut window) = self.all().remove(label) {
            window.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> SessionWindows {
        let windows = SessionWindows::default();
        windows.add("session-1", "K7QM-2XAD-4FTR".to_owned());
        windows
    }

    #[test]
    fn a_new_attempt_stops_the_one_before() {
        let windows = windows();
        let (target, first) = windows.start_attempt("session-1").unwrap();
        assert_eq!(target, "K7QM-2XAD-4FTR");
        let (_, second) = windows.start_attempt("session-1").unwrap();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
    }

    #[test]
    fn closing_a_window_stops_its_connecting() {
        let windows = windows();
        let (_, attempt) = windows.start_attempt("session-1").unwrap();
        windows.close("session-1");
        assert!(attempt.is_cancelled());
        assert!(windows.target("session-1").is_none());
        assert!(windows.start_attempt("session-1").is_none());
    }
}
