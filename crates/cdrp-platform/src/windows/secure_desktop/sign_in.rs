//! Capture and input for the sign-in screen host: a SYSTEM process that shares the screen
//! while nobody is signed in. It always works on whichever desktop is showing. See ADR-013.

use std::time::Duration;

use cdrp_application::ports::{InputInjector, MediaError, RawFrame, ScreenCapture, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo};

use super::desktop::follow_input_desktop;
use super::{agent, token};
use crate::agent_protocol::SignInFiles;
use crate::windows::gdi_capture::GdiScreenCapture;
use crate::windows::input::WindowsInput;

/// Where the service keeps what the sign-in screen host needs. Implemented by the service
/// program, which knows the folders; this crate only knows Windows.
pub trait SignInAccess: Send + Sync {
    /// True when connecting before sign-in is switched on and its files are in place.
    fn is_set_up(&self) -> bool;
    /// Stores the files (switch on) or removes them (switch off).
    fn save(&self, files: Option<SignInFiles>) -> Result<(), String>;
}

/// GDI capture of the desktop that is showing now.
#[derive(Debug, Default)]
pub(crate) struct SignInCapture(GdiScreenCapture);

impl ScreenCapture for SignInCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        self.0.monitors()
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        self.0.start(monitor_id)
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        follow_input_desktop().map_err(MediaError::CaptureUnavailable)?;
        self.0.next_frame(timeout)
    }

    fn stop(&mut self) {
        self.0.stop();
    }
}

/// Input sent to the desktop that is showing now.
#[derive(Debug, Default)]
pub(crate) struct SignInInput;

impl InputInjector for SignInInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        follow_input_desktop().map_err(SystemError::Other)?;
        WindowsInput.inject(event, monitor)
    }
}

/// True when someone is signed in to the session this process runs in. Needs SYSTEM.
pub fn user_signed_in() -> bool {
    agent::current_session()
        .ok()
        .and_then(token::session_user_sid)
        .is_some()
}
