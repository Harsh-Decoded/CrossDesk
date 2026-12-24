//! Reaching what a normal program may not: the secure desktop (sign-in screen, lock screen, UAC
//! prompts) and the windows of programs that run as administrator.
//!
//! Windows shows the secure desktop separately, and only SYSTEM can read or control it.
//! The `CrossDeskService` Windows service starts an *agent* process as SYSTEM in the
//! signed-in user's session. The normal app hands it the remote input (ADR-016), and asks it for
//! screen pictures while the secure desktop is showing (ADR-011).

mod agent;
mod client;
mod desktop;
mod service;
mod sign_in;
mod token;

pub use client::save_sign_in_access;
pub(crate) use client::{AgentInput, SecureAwareCapture};
pub use service::{SIGN_IN_HOST_ARGUMENT, run_windows_service};
pub use sign_in::{SignInAccess, user_signed_in};
pub(crate) use sign_in::{SignInCapture, SignInInput};

fn pipe_name(session: u32) -> String {
    format!(r"\\.\pipe\crossdesk-agent-{session}")
}
