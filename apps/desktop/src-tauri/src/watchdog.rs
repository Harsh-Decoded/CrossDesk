//! Keeps windows usable when their page stops responding.
//!
//! Windows draw their own title bar in HTML. Every page sends a heartbeat; when a visible
//! window misses heartbeats, the system title bar comes back so the window can still be
//! moved, minimized and closed. It goes away again when the page answers.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, WebviewWindow};

const CHECK_EVERY: Duration = Duration::from_secs(1);
const STALL_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub struct Watchdog {
    last_beat: Mutex<HashMap<String, Instant>>,
    system_frame: Mutex<HashSet<String>>,
}

impl Watchdog {
    pub fn start(app: AppHandle) -> Arc<Self> {
        let watchdog = Arc::new(Self::default());
        let worker = Arc::clone(&watchdog);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(CHECK_EVERY);
                worker.check(&app);
            }
        });
        watchdog
    }

    pub fn beat(&self, window: &WebviewWindow) {
        let label = window.label().to_owned();
        if let Ok(mut beats) = self.last_beat.lock() {
            beats.insert(label.clone(), Instant::now());
        }
        let recovered = self
            .system_frame
            .lock()
            .map(|mut set| set.remove(&label))
            .unwrap_or(false);
        if recovered {
            let _ = window.set_decorations(false);
        }
    }

    pub fn forget(&self, label: &str) {
        if let Ok(mut beats) = self.last_beat.lock() {
            beats.remove(label);
        }
        if let Ok(mut set) = self.system_frame.lock() {
            set.remove(label);
        }
    }

    fn check(&self, app: &AppHandle) {
        let now = Instant::now();
        for (label, window) in app.webview_windows() {
            // Hidden pages may slow their timers down; only judge what the user can see.
            let on_screen =
                window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
            let last = self.last_beat(&label, now, on_screen);
            if on_screen && now.duration_since(last) > STALL_AFTER {
                self.show_system_frame(&label, &window);
            }
        }
    }

    fn last_beat(&self, label: &str, now: Instant, on_screen: bool) -> Instant {
        let Ok(mut beats) = self.last_beat.lock() else {
            return now;
        };
        let entry = beats.entry(label.to_owned()).or_insert(now);
        if !on_screen {
            *entry = now;
        }
        *entry
    }

    fn show_system_frame(&self, label: &str, window: &WebviewWindow) {
        let newly_stalled = self
            .system_frame
            .lock()
            .map(|mut set| set.insert(label.to_owned()))
            .unwrap_or(false);
        if newly_stalled {
            tracing::warn!(
                label,
                "window stopped responding; showing the system title bar"
            );
            let _ = window.set_decorations(true);
        }
    }
}
