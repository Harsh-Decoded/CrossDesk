//! App side: send work to the agent while the secure desktop is showing.

use std::fs::{File, OpenOptions};
use std::os::windows::io::AsRawHandle;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cdrp_application::ports::{InputInjector, MediaError, RawFrame, ScreenCapture, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::GetCurrentProcessId;

use super::desktop::secure_desktop_active;
use super::{pipe_name, token};
use crate::agent_protocol::{
    AgentReply, AgentRequest, ScreenRect, SignInFiles, read_message, write_message,
};

/// Connection to this session's agent, opened on first use and reopened after errors.
#[derive(Debug, Default)]
pub(crate) struct AgentClient {
    pipe: Mutex<Option<File>>,
}

impl AgentClient {
    fn request(&self, request: &AgentRequest) -> Result<AgentReply, String> {
        let mut guard = self
            .pipe
            .lock()
            .map_err(|_| "agent lock poisoned".to_owned())?;
        if guard.is_none() {
            *guard = Some(connect()?);
        }
        let Some(pipe) = guard.as_mut() else {
            return Err("agent not connected".to_owned());
        };
        let reply = write_message(pipe, &request.encode())
            .and_then(|()| read_message(pipe))
            .map_err(|error| error.to_string())
            .and_then(|bytes| AgentReply::decode(&bytes).map_err(|error| error.to_string()));
        if reply.is_err() {
            *guard = None;
        }
        reply
    }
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
    match AgentClient::default().request(&AgentRequest::SignInAccess(files))? {
        AgentReply::Done => Ok(()),
        AgentReply::Failed(reason) => Err(reason),
        AgentReply::Frame { .. } => Err("unexpected agent reply".to_owned()),
    }
}

/// Screen capture that switches to the agent while the secure desktop is showing.
pub(crate) struct SecureAwareCapture {
    inner: Box<dyn ScreenCapture>,
    agent: Arc<AgentClient>,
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
    pub fn new(inner: Box<dyn ScreenCapture>, agent: Arc<AgentClient>) -> Self {
        Self {
            inner,
            agent,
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
        match self
            .agent
            .request(&AgentRequest::Capture(ScreenRect::from(monitor)))
        {
            Ok(AgentReply::Failed(error)) | Err(error) => {
                if self.agent_error.as_ref() != Some(&error) {
                    tracing::warn!(%error, "cannot show the sign-in or lock screen");
                    self.agent_error = Some(error);
                }
                None
            }
            Ok(reply) => {
                self.agent_error = None;
                reply.into_frame()
            }
        }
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

/// Input that goes through the agent while the secure desktop is showing.
pub(crate) struct SecureAwareInput {
    inner: Arc<dyn InputInjector>,
    agent: Arc<AgentClient>,
}

impl SecureAwareInput {
    pub fn new(inner: Arc<dyn InputInjector>, agent: Arc<AgentClient>) -> Self {
        Self { inner, agent }
    }
}

impl InputInjector for SecureAwareInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        if !secure_desktop_active() {
            return self.inner.inject(event, monitor);
        }
        let request = AgentRequest::Input {
            screen: ScreenRect::from(monitor),
            event: event.clone(),
        };
        match self.agent.request(&request) {
            Ok(AgentReply::Done) => Ok(()),
            Ok(AgentReply::Failed(reason)) | Err(reason) => Err(SystemError::Other(reason)),
            Ok(AgentReply::Frame { .. }) => {
                Err(SystemError::Other("unexpected agent reply".to_owned()))
            }
        }
    }
}
