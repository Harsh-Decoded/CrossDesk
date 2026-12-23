//! App side: send work to the agent.

use std::fs::{File, OpenOptions};
use std::os::windows::io::AsRawHandle;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cdrp_application::ports::{InputInjector, MediaError, RawFrame, ScreenCapture, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::GetCurrentProcessId;

use super::desktop::secure_desktop_active;
use super::{pipe_name, token};
use crate::agent_connection::{AgentConnection, AgentError};
use crate::agent_protocol::{AgentReply, AgentRequest, ScreenRect, SignInFiles};
use crate::windows::input::WindowsInput;

/// The agent needs far less, also for a picture of a large screen.
const AGENT_WAIT: Duration = Duration::from_secs(5);
/// The app says "not changed" after that, which must be true. So a slow disk gets more time.
const SIGN_IN_ACCESS_WAIT: Duration = Duration::from_secs(30);
const AGENT_IDLE: Duration = Duration::from_secs(10);

/// Connection to this session's agent, opened on first use. The agent serves one connection
/// at a time, so everything in this process shares this one.
static AGENT: Mutex<Option<AgentConnection>> = Mutex::new(None);

fn ask_agent(request: &AgentRequest, wait: Duration) -> Result<AgentReply, AgentError> {
    let mut shared = AGENT
        .lock()
        .map_err(|error| AgentError::NotReached(error.to_string()))?;
    if let Some(agent) = shared.take() {
        match agent.ask(request, wait) {
            // Closed because nobody used it, or the service has started its agent again.
            Err(AgentError::NotReached(_)) => {}
            Err(error) => return Err(error),
            Ok(reply) => {
                *shared = Some(agent);
                return Ok(reply);
            }
        }
    }
    let agent = AgentConnection::new(connect().map_err(AgentError::NotReached)?, AGENT_IDLE)?;
    let reply = agent.ask(request, wait)?;
    *shared = Some(agent);
    Ok(reply)
}

fn connect() -> Result<File, String> {
    let mut session = 0u32;
    #[allow(unsafe_code)]
    // SAFETY: plain Win32 calls writing to a local.
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &raw mut session) }
        .map_err(|error| error.to_string())?;
    let pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name(session))
        .map_err(|error| format!("the CrossDesk service is not running ({error})"))?;
    // Input typed on the sign-in screen may be a password: only talk to the real agent.
    if !token::owner_is_local_system(HANDLE(pipe.as_raw_handle())) {
        return Err("the agent pipe is not owned by SYSTEM".to_owned());
    }
    Ok(pipe)
}

/// Asks the service to switch connecting before sign-in on (with the files the sign-in
/// screen host needs) or off. Fails when the CrossDesk service is not running.
pub fn save_sign_in_access(files: Option<SignInFiles>) -> Result<(), String> {
    let reply = ask_agent(&AgentRequest::SignInAccess(files), SIGN_IN_ACCESS_WAIT)
        .map_err(|error| error.to_string())?;
    match reply {
        AgentReply::Done => Ok(()),
        AgentReply::Failed(reason) => Err(reason),
        AgentReply::Frame { .. } => Err("unexpected agent reply".to_owned()),
    }
}

/// Screen capture that switches to the agent while the secure desktop is showing.
pub(crate) struct SecureAwareCapture {
    inner: Box<dyn ScreenCapture>,
    monitor: Option<MonitorInfo>,
    last_agent_frame: Option<Instant>,
    /// The last agent error, so a broken agent is logged once and not for every frame.
    agent_error: Option<String>,
}

impl std::fmt::Debug for SecureAwareCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecureAwareCapture").finish_non_exhaustive()
    }
}

impl SecureAwareCapture {
    pub fn new(inner: Box<dyn ScreenCapture>) -> Self {
        Self {
            inner,
            monitor: None,
            last_agent_frame: None,
            agent_error: None,
        }
    }

    fn agent_frame(&mut self, monitor: &MonitorInfo, timeout: Duration) -> Option<RawFrame> {
        // GDI returns at once; keep to the requested frame rate.
        if let Some(wait) = self
            .last_agent_frame
            .map(|last| timeout.saturating_sub(last.elapsed()))
        {
            std::thread::sleep(wait);
        }
        self.last_agent_frame = Some(Instant::now());
        match ask_agent(
            &AgentRequest::Capture(ScreenRect::from(monitor)),
            AGENT_WAIT,
        ) {
            Ok(AgentReply::Failed(error)) => self.no_picture(error),
            Err(error) => self.no_picture(error.to_string()),
            Ok(reply) => {
                self.agent_error = None;
                reply.into_frame()
            }
        }
    }

    fn no_picture(&mut self, error: String) -> Option<RawFrame> {
        if self.agent_error.as_ref() != Some(&error) {
            tracing::warn!(%error, "cannot show the sign-in or lock screen");
            self.agent_error = Some(error);
        }
        None
    }
}

impl ScreenCapture for SecureAwareCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        self.inner.monitors()
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        self.monitor = self
            .inner
            .monitors()?
            .into_iter()
            .find(|monitor| monitor.id == monitor_id);
        self.inner.start(monitor_id)
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        match self.monitor.clone() {
            Some(monitor) if secure_desktop_active() => Ok(self.agent_frame(&monitor, timeout)),
            _ => self.inner.next_frame(timeout),
        }
    }

    fn stop(&mut self) {
        self.inner.stop();
    }

    fn can_hide_pointer(&self) -> bool {
        self.inner.can_hide_pointer()
    }

    /// The agent never draws the pointer.
    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        self.inner.show_pointer(shown)
    }
}

/// Input that goes through the agent, which may reach every window.
///
/// Windows drops the input of a normal program without an error while a window of a program that
/// runs as administrator is in front, such as Task Manager. See ADR-016. Without the agent, the
/// windows of normal programs can still be reached.
#[derive(Debug, Default)]
pub(crate) struct AgentInput {
    agent_is_missing: AtomicBool,
}

impl InputInjector for AgentInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        let request = AgentRequest::Input {
            screen: ScreenRect::from(monitor),
            event: event.clone(),
        };
        match ask_agent(&request, AGENT_WAIT) {
            Ok(AgentReply::Done) => {
                self.agent_is_missing.store(false, Ordering::Relaxed);
                Ok(())
            }
            Ok(AgentReply::Failed(reason)) => Err(SystemError::Other(reason)),
            Ok(AgentReply::Frame { .. }) => {
                Err(SystemError::Other("unexpected agent reply".to_owned()))
            }
            Err(AgentError::NotReached(error)) => {
                if !self.agent_is_missing.swap(true, Ordering::Relaxed) {
                    tracing::warn!(%error, "input cannot reach windows of administrator programs");
                }
                WindowsInput.inject(event, monitor)
            }
            // A key that stays down is worse than letting go of it twice.
            Err(AgentError::NoReply(_)) if lets_go(event) => WindowsInput.inject(event, monitor),
            // Not done again: a click or a key twice is worse than one that is lost.
            Err(error) => Err(SystemError::Other(error.to_string())),
        }
    }
}

fn lets_go(event: &InputEvent) -> bool {
    matches!(
        event,
        InputEvent::Key { pressed: false, .. } | InputEvent::MouseButton { pressed: false, .. }
    )
}
