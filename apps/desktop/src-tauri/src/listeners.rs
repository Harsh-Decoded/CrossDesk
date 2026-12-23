//! Tells the windows, the tray and the system what happens in the core.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use cdrp_app::{AppListener, HostScreen};
use cdrp_presentation::{Ask, FileRow, Notice, Person};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::tray;
use crate::windows::{MAIN_WINDOW, reveal_main_window};

/// The overview on the screen is out of date.
const EVENT_CHANGED: &str = "overview-changed";
/// One file moved on.
const EVENT_FILE: &str = "file-changed";
/// Network addresses change and "since" texts grow old, so the screens are renewed anyway.
const RENEW_EVERY: Duration = Duration::from_secs(15);

/// Says that something changed. Many changes at once are shown together.
pub type Changes = Sender<()>;

pub fn changes() -> (Changes, Receiver<()>) {
    channel()
}

/// Renews the tray and tells the main window, after each change and now and then.
pub fn show_changes(app: AppHandle, changes: Receiver<()>) {
    std::thread::spawn(move || {
        loop {
            tray::refresh(&app);
            let _ = app.emit_to(MAIN_WINDOW, EVENT_CHANGED, ());
            match changes.recv_timeout(RENEW_EVERY) {
                Ok(()) => while changes.try_recv().is_ok() {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

/// A notice drawn by the system.
pub fn show_notice(app: &AppHandle, notice: &Notice) {
    let shown = app
        .notification()
        .builder()
        .title(&notice.title)
        .body(&notice.text)
        .show();
    if let Err(error) = shown {
        tracing::warn!(%error, "a notice could not be shown");
    }
}

pub struct UiListener {
    app: AppHandle,
    changes: Changes,
}

impl UiListener {
    pub fn new(app: AppHandle, changes: Changes) -> Self {
        Self { app, changes }
    }
}

impl AppListener for UiListener {
    fn changed(&self) {
        let _ = self.changes.send(());
    }

    fn file(&self, row: &FileRow) {
        let _ = self.app.emit(EVENT_FILE, row);
    }
}

pub struct UiHostScreen {
    app: AppHandle,
}

impl UiHostScreen {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl HostScreen for UiHostScreen {
    /// The question is in the main window, so the window comes to the front. The notice is for
    /// systems that do not let a window do that.
    fn someone_asks(&self, _ask: &Ask, notice: &Notice) {
        let is_in_front = self
            .app
            .get_webview_window(MAIN_WINDOW)
            .is_some_and(|window| window.is_focused().unwrap_or(false));
        if !is_in_front {
            show_notice(&self.app, notice);
            reveal_main_window(&self.app);
        }
    }

    /// Calm on purpose: nothing comes to the front. The tray icon turns amber.
    fn connected(&self, _person: &Person, notice: &Notice) {
        show_notice(&self.app, notice);
    }
}
