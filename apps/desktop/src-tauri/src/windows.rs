//! Each session gets its own window. This module opens those windows and remembers what each one
//! is connected to, so that closing a window ends its session.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use cdrp_app::CancellationToken;
use cdrp_application::viewer::ViewerSession;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW: &str = "main";
const SESSION_PREFIX: &str = "session-";

/// Brings the main window to the front, for example when someone asks to connect.
pub fn reveal_main_window(app: &AppHandle) {
    reveal_window(app, MAIN_WINDOW);
}

fn reveal_window(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// A session that a window shows, and since when.
#[derive(Debug)]
struct ShownSession {
    session: ViewerSession,
    since: Instant,
}

/// A session that the person at this computer ended.
#[derive(Debug, PartialEq, Eq)]
pub struct EndedSession {
    /// The name of the other device.
    pub device: String,
    pub seconds: u64,
}

/// What a session window does now.
#[derive(Debug)]
enum Stage {
    /// Also while its page still loads: it connects as soon as it can.
    Connecting,
    Connected(ShownSession),
    /// It shows a message.
    Over,
}

#[derive(Debug)]
struct SessionWindow {
    /// The ID or address of the other device.
    target: String,
    /// Stops the newest attempt to connect, and silences its session.
    attempt: CancellationToken,
    stage: Stage,
}

impl SessionWindow {
    fn stop(&mut self) {
        self.attempt.cancel();
        if let Stage::Connected(shown) = std::mem::replace(&mut self.stage, Stage::Over) {
            shown.session.disconnect();
        }
    }

    fn shown(&self) -> Option<&ShownSession> {
        match &self.stage {
            Stage::Connected(shown) => Some(shown),
            Stage::Connecting | Stage::Over => None,
        }
    }

    fn connects_to(&self, target: &str) -> bool {
        matches!(self.stage, Stage::Connecting) && self.target == target
    }
}

#[derive(Debug, Default)]
pub struct SessionWindows {
    windows: Mutex<HashMap<String, SessionWindow>>,
}

impl SessionWindows {
    /// Opens a window for the device `target`. Its page connects as soon as it has loaded.
    ///
    /// If a window is connecting to that device already, it comes to the front instead: a second
    /// one would ask the person there again.
    pub fn open(&self, app: &AppHandle, target: String, title: &str) -> tauri::Result<()> {
        let label = format!("{SESSION_PREFIX}{}", uuid::Uuid::new_v4().simple());
        if let Err(connecting) = self.add(&label, target) {
            reveal_window(app, &connecting);
            return Ok(());
        }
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

    /// Fails with the label of the window that is connecting to the same device already.
    fn add(&self, label: &str, target: String) -> Result<(), String> {
        let mut windows = self.all();
        let connecting = windows
            .iter()
            .find(|(_, window)| window.connects_to(&target));
        if let Some((connecting, _)) = connecting {
            return Err(connecting.clone());
        }
        let window = SessionWindow {
            target,
            attempt: CancellationToken::new(),
            stage: Stage::Connecting,
        };
        windows.insert(label.to_owned(), window);
        Ok(())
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
        window.stage = Stage::Connecting;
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
                window.stage = Stage::Connected(ShownSession {
                    session,
                    since: Instant::now(),
                });
                true
            }
            _ => {
                session.disconnect();
                false
            }
        }
    }

    /// The window shows why it could not connect. A newer attempt goes on.
    pub fn attempt_failed(&self, label: &str, attempt: &CancellationToken) {
        if let Some(window) = self.all().get_mut(label)
            && !attempt.is_cancelled()
        {
            window.stage = Stage::Over;
        }
    }

    pub fn session(&self, label: &str) -> Option<ViewerSession> {
        let windows = self.all();
        Some(windows.get(label)?.shown()?.session.clone())
    }

    /// Ends the session of a window. The window itself stays, with a message. Returns `None` if the
    /// session was over already: then the core tells the window why.
    ///
    /// The core reports the end only after its goodbye to the other device. That takes a second
    /// when the network is gone, so the window does not wait for the report and never gets it.
    pub fn disconnect(&self, label: &str) -> Option<EndedSession> {
        let mut windows = self.all();
        let window = windows.get_mut(label)?;
        let shown = window.shown()?;
        if !shown.session.is_active() {
            return None;
        }
        let ended = EndedSession {
            device: shown.session.host().name.to_string(),
            seconds: shown.since.elapsed().as_secs(),
        };
        window.stop();
        Some(ended)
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
    use std::sync::Arc;

    use cdrp_app::SessionNews;
    use tokio::runtime::Handle;

    use super::*;
    use crate::test_devices::{Device, Screen, eventually};

    const TARGET: &str = "K7QM-2XAD-4FTR";

    fn windows() -> SessionWindows {
        let windows = SessionWindows::default();
        windows.add("session-1", TARGET.to_owned()).unwrap();
        windows
    }

    #[test]
    fn a_device_is_asked_by_one_window_at_a_time() {
        let windows = windows();
        let open = |label: &str| windows.add(label, TARGET.to_owned());
        let first = Err("session-1".to_owned());
        assert_eq!(open("session-2"), first, "its page still loads");
        let (_, attempt) = windows.start_attempt("session-1").unwrap();
        assert_eq!(open("session-2"), first, "it connects");
        assert_eq!(windows.add("another", "192.168.1.31".to_owned()), Ok(()));

        windows.attempt_failed("session-1", &attempt);
        assert_eq!(open("session-2"), Ok(()));
        windows.close("session-2");
        windows.start_attempt("session-1").unwrap();
        assert_eq!(open("session-3"), first, "it tries again");
    }

    #[test]
    fn an_attempt_that_was_replaced_says_nothing_about_the_new_one() {
        let windows = windows();
        let (_, first) = windows.start_attempt("session-1").unwrap();
        windows.start_attempt("session-1").unwrap();
        windows.attempt_failed("session-1", &first);
        assert!(windows.add("session-2", TARGET.to_owned()).is_err());
    }

    #[test]
    fn a_new_attempt_stops_the_one_before() {
        let windows = windows();
        let (target, first) = windows.start_attempt("session-1").unwrap();
        assert_eq!(target, TARGET);
        let (_, second) = windows.start_attempt("session-1").unwrap();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_ends_at_once_also_when_the_other_device_is_gone() {
        let far_away = tokio::runtime::Runtime::new().unwrap();
        let host = Device::new("Front desk PC", far_away.handle().clone());
        let address = host.open_to_others();
        let viewer = Device::new("Studio workstation", Handle::current());
        let windows = windows();
        let (_, attempt) = windows.start_attempt("session-1").unwrap();
        let screen = Arc::new(Screen::default());
        let connected = viewer
            .connect(&host, &address, Arc::clone(&screen), &attempt)
            .await;
        assert!(windows.show_session("session-1", &attempt, connected.session));
        let second = windows.add("session-2", TARGET.to_owned());
        assert_eq!(
            second,
            Ok(()),
            "a device that is connected can be opened again"
        );
        // Someone was asked. Nothing else is news so far.
        screen.news.lock().unwrap().clear();

        // Its network breaks: it answers nothing any more, not even the goodbye.
        far_away.shutdown_background();
        let ended = windows.disconnect("session-1");
        assert_eq!(ended.unwrap().device, "Front desk PC");
        assert_eq!(windows.disconnect("session-1"), None, "it is over already");

        // The window can connect again meanwhile, so the late report must not reach it.
        let core_is_done = || Arc::strong_count(&screen) == 1;
        assert!(!core_is_done());
        eventually(core_is_done).await;
        assert_eq!(*screen.news.lock().unwrap(), []);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_that_the_other_device_ended_is_reported_by_the_core() {
        let host = Device::new("Front desk PC", Handle::current());
        let address = host.open_to_others();
        let viewer = Device::new("Studio workstation", Handle::current());
        let windows = windows();
        let (_, attempt) = windows.start_attempt("session-1").unwrap();
        let screen = Arc::new(Screen::default());
        let connected = viewer
            .connect(&host, &address, Arc::clone(&screen), &attempt)
            .await;
        assert!(windows.show_session("session-1", &attempt, connected.session));

        host.app.end_everyone();
        let is_over = || {
            let news = screen.news.lock().unwrap();
            matches!(news.last(), Some(SessionNews::Ended(_)))
        };
        eventually(is_over).await;
        assert_eq!(windows.disconnect("session-1"), None);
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
