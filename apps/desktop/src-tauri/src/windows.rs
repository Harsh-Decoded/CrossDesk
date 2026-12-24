//! Each session gets its own window. This module opens those windows and remembers what each one
//! is connected to, so that closing a window ends its session.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use cdrp_app::CancellationToken;
use cdrp_application::viewer::ViewerSession;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::goodbyes::{Goodbye, Goodbyes};

pub const MAIN_WINDOW: &str = "main";
const SESSION_PREFIX: &str = "session-";

/// Brings the main window to the front, for example when someone asks to connect.
pub fn reveal_main_window(app: &AppHandle) {
    reveal_window(app, MAIN_WINDOW);
}

pub fn reveal_window(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// A window that starts to connect.
#[derive(Debug)]
pub struct NewAttempt {
    pub target: String,
    /// Stops it, and silences its session.
    pub cancel: CancellationToken,
    pub goodbye: Goodbye,
}

/// Why a window does not connect again.
#[derive(Debug, PartialEq, Eq)]
pub enum NoAttempt {
    /// The window was closed, or the app ends.
    Over,
    /// The window with this label is connecting to the same device already.
    AnotherWindow(String),
}

/// What a session window does now.
#[derive(Debug)]
enum Stage {
    /// Also while its page still loads: it connects as soon as it can.
    Connecting,
    Connected(ViewerSession),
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
    /// The person works in it.
    is_focused: bool,
}

impl SessionWindow {
    fn stop(&mut self) {
        self.attempt.cancel();
        self.disconnect();
        self.stage = Stage::Over;
    }

    /// Ends the session. If there is one, the core tells the window so at once.
    fn disconnect(&mut self) {
        if let Stage::Connected(session) = &self.stage {
            session.disconnect();
            self.stage = Stage::Over;
        }
    }

    fn connects_to(&self, target: &str) -> bool {
        matches!(self.stage, Stage::Connecting) && self.target == target
    }
}

/// The label of the window that is connecting to the device `target`.
fn connecting_to(target: &str, windows: &HashMap<String, SessionWindow>) -> Option<String> {
    let mut windows = windows.iter();
    let connecting = windows.find(|(_, window)| window.connects_to(target));
    connecting.map(|(label, _)| label.clone())
}

#[derive(Debug, Default)]
pub struct SessionWindows {
    windows: Mutex<HashMap<String, SessionWindow>>,
    goodbyes: Goodbyes,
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
            // Smaller, and the tools of a computer no longer fit on one line below the name.
            .min_inner_size(800.0, 420.0)
            .decorations(false)
            // Reload, print and find belong to a browser. The main window has this in its settings.
            .browser_accelerator_keys(false)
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
        if let Some(connecting) = connecting_to(&target, &windows) {
            return Err(connecting);
        }
        let window = SessionWindow {
            target,
            attempt: CancellationToken::new(),
            stage: Stage::Connecting,
            is_focused: false,
        };
        windows.insert(label.to_owned(), window);
        Ok(())
    }

    pub fn target(&self, label: &str) -> Option<String> {
        self.all().get(label).map(|window| window.target.clone())
    }

    /// Starts to connect the window again. This stops what it did before.
    pub fn start_attempt(&self, label: &str) -> Result<NewAttempt, NoAttempt> {
        let mut windows = self.all();
        let window = windows.get(label).ok_or(NoAttempt::Over)?;
        let target = window.target.clone();
        let connecting = connecting_to(&target, &windows);
        if let Some(another) = connecting.filter(|connecting| connecting != label) {
            return Err(NoAttempt::AnotherWindow(another));
        }
        let goodbye = self.goodbyes.one_more().ok_or(NoAttempt::Over)?;
        let window = windows.get_mut(label).ok_or(NoAttempt::Over)?;
        window.stop();
        window.attempt = CancellationToken::new();
        window.stage = Stage::Connecting;
        Ok(NewAttempt {
            target,
            cancel: window.attempt.clone(),
            goodbye,
        })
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
                session.set_in_use(window.is_focused);
                window.stage = Stage::Connected(session);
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
        match &self.all().get(label)?.stage {
            Stage::Connected(session) => Some(session.clone()),
            Stage::Connecting | Stage::Over => None,
        }
    }

    /// The person comes into a window, or leaves it.
    pub fn focused(&self, label: &str, is_focused: bool) {
        if let Some(window) = self.all().get_mut(label) {
            window.is_focused = is_focused;
            if let Stage::Connected(session) = &window.stage {
                session.set_in_use(is_focused);
            }
        }
    }

    /// Ends the session of a window. The window itself stays, with a message.
    pub fn disconnect(&self, label: &str) {
        if let Some(window) = self.all().get_mut(label) {
            window.disconnect();
        }
    }

    /// Ends the sessions of all windows for good, and returns when the other devices know it. That
    /// takes about a second at most.
    pub fn quit(&self) {
        self.goodbyes.no_more();
        for window in self.all().values_mut() {
            window.stop();
        }
        self.goodbyes.wait();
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
    use std::time::{Duration, Instant};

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

    /// How often the window heard that its session is over.
    fn ends(screen: &Screen) -> usize {
        let news = screen.news.lock().unwrap();
        let is_end = |news: &&SessionNews| matches!(news, SessionNews::Ended(_));
        news.iter().filter(is_end).count()
    }

    #[test]
    fn a_device_is_asked_by_one_window_at_a_time() {
        let windows = windows();
        let open = |label: &str| windows.add(label, TARGET.to_owned());
        let first = Err("session-1".to_owned());
        assert_eq!(open("session-2"), first, "its page still loads");
        let attempt = windows.start_attempt("session-1").unwrap().cancel;
        assert_eq!(open("session-2"), first, "it connects");
        assert_eq!(windows.add("another", "192.168.1.31".to_owned()), Ok(()));

        windows.attempt_failed("session-1", &attempt);
        assert_eq!(open("session-2"), Ok(()));
        let ask_again = windows.start_attempt("session-1").unwrap_err();
        let second = NoAttempt::AnotherWindow("session-2".to_owned());
        assert_eq!(ask_again, second, "that one asks already");
        windows.start_attempt("session-2").unwrap();
        windows.close("session-2");
        windows.start_attempt("session-1").unwrap();
        assert_eq!(open("session-3"), first, "it tries again");
    }

    #[test]
    fn an_attempt_that_was_replaced_says_nothing_about_the_new_one() {
        let windows = windows();
        let first = windows.start_attempt("session-1").unwrap().cancel;
        windows.start_attempt("session-1").unwrap();
        windows.attempt_failed("session-1", &first);
        assert!(windows.add("session-2", TARGET.to_owned()).is_err());
    }

    #[test]
    fn a_new_attempt_stops_the_one_before() {
        let windows = windows();
        let first = windows.start_attempt("session-1").unwrap();
        assert_eq!(first.target, TARGET);
        let second = windows.start_attempt("session-1").unwrap();
        assert!(first.cancel.is_cancelled());
        assert!(!second.cancel.is_cancelled());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_ends_at_once_also_when_the_other_device_is_gone() {
        let far_away = tokio::runtime::Runtime::new().unwrap();
        let host = Device::new("Front desk PC", far_away.handle().clone());
        let address = host.open_to_others();
        let viewer = Device::new("Studio workstation", Handle::current());
        let windows = windows();
        let attempt = windows.start_attempt("session-1").unwrap().cancel;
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

        // Its network breaks: it answers nothing any more, not even the goodbye.
        far_away.shutdown_background();
        windows.disconnect("session-1");
        assert!(windows.session("session-1").is_none());
        eventually(|| ends(&screen) == 1).await;
        let core_says_goodbye = Arc::strong_count(&screen) > 1;
        assert!(core_says_goodbye, "the window did not wait for that");

        windows.disconnect("session-1");
        eventually(|| Arc::strong_count(&screen) == 1).await;
        assert_eq!(ends(&screen), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_that_the_other_device_ended_is_reported_by_the_core() {
        let host = Device::new("Front desk PC", Handle::current());
        let address = host.open_to_others();
        let viewer = Device::new("Studio workstation", Handle::current());
        let windows = windows();
        let attempt = windows.start_attempt("session-1").unwrap().cancel;
        let screen = Arc::new(Screen::default());
        let connected = viewer
            .connect(&host, &address, Arc::clone(&screen), &attempt)
            .await;
        assert!(windows.show_session("session-1", &attempt, connected.session));

        host.app.end_everyone();
        eventually(|| ends(&screen) == 1).await;
        // Just too late: the person did not see it yet.
        windows.disconnect("session-1");
        eventually(|| Arc::strong_count(&screen) == 1).await;
        assert_eq!(ends(&screen), 1);
    }

    /// Like the app: when `quit` returns, the process is gone.
    fn quit_and_vanish(windows: &SessionWindows, process: tokio::runtime::Runtime) {
        tokio::task::block_in_place(|| windows.quit());
        process.shutdown_background();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_app_that_quits_tells_the_other_device_first() {
        let process = tokio::runtime::Runtime::new().unwrap();
        let host = Device::new("Front desk PC", Handle::current());
        let address = host.open_to_others();
        let viewer = Device::new("Studio workstation", process.handle().clone());
        let windows = windows();
        let new = windows.start_attempt("session-1").unwrap();
        let screen = Arc::new(Screen::with(new.goodbye));
        let connected = viewer.connect(&host, &address, screen, &new.cancel).await;
        assert!(windows.show_session("session-1", &new.cancel, connected.session));
        assert_eq!(host.app.people().persons.len(), 1);

        quit_and_vanish(&windows, process);
        // Without the goodbye the host would find out only after 30 seconds.
        eventually(|| host.app.people().persons.is_empty()).await;
        assert_eq!(
            windows.start_attempt("session-1").unwrap_err(),
            NoAttempt::Over
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_app_that_quits_takes_back_its_question() {
        let process = tokio::runtime::Runtime::new().unwrap();
        let host = Device::new("Front desk PC", Handle::current());
        let address = host.open_to_others();
        let viewer = Arc::new(Device::new("Studio workstation", process.handle().clone()));
        let windows = windows();
        let new = windows.start_attempt("session-1").unwrap();
        let screen = Arc::new(Screen::with(new.goodbye));
        let asking = Arc::clone(&viewer);
        process.spawn(async move {
            let _ = asking
                .app
                .connect(&address, None, screen, &new.cancel)
                .await;
        });
        let is_asked = || host.app.overview(&[]).ask.is_some();
        eventually(is_asked).await;

        quit_and_vanish(&windows, process);
        eventually(|| !is_asked()).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_app_that_quits_does_not_wait_long_for_a_device_that_is_gone() {
        let far_away = tokio::runtime::Runtime::new().unwrap();
        let host = Device::new("Front desk PC", far_away.handle().clone());
        let address = host.open_to_others();
        let viewer = Device::new("Studio workstation", Handle::current());
        let windows = windows();
        let new = windows.start_attempt("session-1").unwrap();
        let screen = Arc::new(Screen::with(new.goodbye));
        let connected = viewer.connect(&host, &address, screen, &new.cancel).await;
        assert!(windows.show_session("session-1", &new.cancel, connected.session));
        far_away.shutdown_background();

        let start = Instant::now();
        tokio::task::block_in_place(|| windows.quit());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn closing_a_window_stops_its_connecting() {
        let windows = windows();
        let attempt = windows.start_attempt("session-1").unwrap().cancel;
        windows.close("session-1");
        assert!(attempt.is_cancelled());
        assert!(windows.target("session-1").is_none());
        assert_eq!(
            windows.start_attempt("session-1").unwrap_err(),
            NoAttempt::Over
        );
    }
}
