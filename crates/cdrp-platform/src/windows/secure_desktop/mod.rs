//! Reaching the secure desktop (sign-in screen, lock screen, UAC prompts).
//!
//! Windows shows these on a separate desktop that only SYSTEM can read or control.
//! The `CrossDeskService` Windows service starts an *agent* process as SYSTEM in the
//! signed-in user's session. While the secure desktop is showing, the normal app asks the
//! agent for screen pictures and hands it the remote input. See ADR-011.

mod agent;
mod client;
mod desktop;
mod service;
mod sign_in;
mod token;

pub use client::save_sign_in_access;
pub(crate) use client::{AgentClient, SecureAwareCapture, SecureAwareInput};
pub use service::{SIGN_IN_HOST_ARGUMENT, run_windows_service};
pub use sign_in::{SignInAccess, user_signed_in};
pub(crate) use sign_in::{SignInCapture, SignInInput};

fn pipe_name(session: u32) -> String {
    format!(r"\\.\pipe\crossdesk-agent-{session}")
}
