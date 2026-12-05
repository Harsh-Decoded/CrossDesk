//! Each remote session gets its own window. This module opens those windows and remembers
//! which session belongs to which window, so closing a window ends its session.

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::dto::ConnectDto;

pub const MAIN_WINDOW: &str = "main";
const SESSION_PREFIX: &str = "session-";

pub fn is_session_window(label: &str) -> bool {
    label.starts_with(SESSION_PREFIX)
}

/// Brings the main window to the front, e.g. when someone asks to connect.
pub fn reveal_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Connection requests waiting for their window, and sessions shown in each window.
#[derive(Default)]
pub struct SessionWindows {
    pending: Mutex<HashMap<String, ConnectDto>>,
    live: Mutex<HashMap<String, String>>,
}

impl std::fmt::Debug for SessionWindows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionWindows").finish_non_exhaustive()
    }
}

impl SessionWindows {
    /// Opens a new window that will connect with `request` once its page has loaded.
    /// The password stays here in Rust and never goes back to a web page.
    pub fn open(&self, app: &AppHandle, request: ConnectDto) -> tauri::Result<()> {
        let label = format!("{SESSION_PREFIX}{}", uuid::Uuid::new_v4().simple());
        let title = format!("{} - CrossDesk", request.address);
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(label.clone(), request);
        }
        WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
            .title(title)
            .inner_size(1280.0, 800.0)
            .min_inner_size(640.0, 420.0)
            .decorations(false)
            .center()
            .build()?;
        Ok(())
    }

    /// The address a window is about to connect to, for its "Connecting…" screen.
    pub fn pending_address(&self, label: &str) -> Option<String> {
        let pending = self.pending.lock().ok()?;
        pending.get(label).map(|request| request.address.clone())
    }

    pub fn take_pending(&self, label: &str) -> Option<ConnectDto> {
        self.pending.lock().ok()?.remove(label)
    }

    pub fn attach(&self, label: &str, session_id: String) {
        if let Ok(mut live) = self.live.lock() {
            live.insert(label.to_owned(), session_id);
        }
    }

    /// Forgets a closed window. Returns the session it was showing, if any.
    pub fn detach(&self, label: &str) -> Option<String> {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(label);
        }
        self.live.lock().ok()?.remove(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::AuthMethodDto;

    fn request() -> ConnectDto {
        ConnectDto {
            address: "192.168.1.31".to_owned(),
            method: AuthMethodDto::Attended,
            password: None,
            remember: false,
        }
    }

    #[test]
    fn pending_request_is_taken_once() {
        let windows = SessionWindows::default();
        windows
            .pending
            .lock()
            .unwrap()
            .insert("session-1".to_owned(), request());
        assert_eq!(
            windows.pending_address("session-1").as_deref(),
            Some("192.168.1.31")
        );
        assert!(windows.take_pending("session-1").is_some());
        assert!(windows.take_pending("session-1").is_none());
    }

    #[test]
    fn closing_a_window_returns_its_session() {
        let windows = SessionWindows::default();
        windows.attach("session-1", "abc".to_owned());
        assert_eq!(windows.detach("session-1").as_deref(), Some("abc"));
        assert!(windows.detach("session-1").is_none());
    }

    #[test]
    fn recognizes_session_windows() {
        assert!(is_session_window("session-42"));
        assert!(!is_session_window(MAIN_WINDOW));
    }
}
