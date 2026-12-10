//! The agent: runs as SYSTEM in the user's session and serves screen pictures and input
//! for whichever desktop is showing, including the secure desktop.

use std::fs::File;
use std::os::windows::io::{FromRawHandle, OwnedHandle as StdOwnedHandle};
use std::path::Path;
use std::sync::Arc;

use cdrp_application::ports::InputInjector;
use windows::Win32::Foundation::{HLOCAL, INVALID_HANDLE_VALUE, LocalFree};
use windows::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::HSTRING;

use super::desktop::DesktopFollower;
use super::sign_in::SignInAccess;
use super::{pipe_name, token};
use crate::agent_protocol::{AgentReply, AgentRequest, read_message, write_message};
use crate::windows::gdi_capture;
use crate::windows::input::WindowsInput;

const PIPE_BUFFER_BYTES: u32 = 1024 * 1024;
const SDDL_REVISION_1: u32 = 1;

/// Serves the app until the process is stopped by the service.
pub(crate) fn run_agent(sign_in: &Arc<dyn SignInAccess>) -> Result<(), String> {
    let session = current_session()?;
    let name = pipe_name(session);
    let mut first = true;
    loop {
        let pipe = create_pipe(&name, session, first)?;
        first = false;
        serve(pipe, sign_in.as_ref());
    }
}

pub(crate) fn current_session() -> Result<u32, String> {
    let mut session = 0u32;
    #[allow(unsafe_code)]
    // SAFETY: plain Win32 calls writing to a local.
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &raw mut session) }
        .map_err(|error| format!("cannot read the session id: {error}"))?;
    Ok(session)
}

/// Only SYSTEM and the user signed in to this session may open the pipe. SYSTEM is set
/// as the owner (`O:SY`): the app checks that before it trusts the pipe.
fn security_descriptor(session: u32) -> String {
    match token::session_user_sid(session) {
        Some(user) => format!("O:SYD:P(A;;GA;;;SY)(A;;GRGW;;;{user})"),
        None => "O:SYD:P(A;;GA;;;SY)".to_owned(),
    }
}

fn create_pipe(name: &str, session: u32, first: bool) -> Result<File, String> {
    let sddl = HSTRING::from(security_descriptor(session));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    #[allow(unsafe_code)]
    // SAFETY: the descriptor is freed with LocalFree after the pipe is created.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &raw mut descriptor,
            None,
        )
    }
    .map_err(|error| format!("bad pipe security descriptor: {error}"))?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    // The first instance must be ours, so another program cannot claim the name first.
    let open_mode = if first {
        PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        PIPE_ACCESS_DUPLEX
    };
    #[allow(unsafe_code)]
    // SAFETY: all pointers point to locals that outlive the call.
    let handle = unsafe {
        let handle = CreateNamedPipeW(
            &HSTRING::from(name),
            open_mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            PIPE_BUFFER_BYTES,
            PIPE_BUFFER_BYTES,
            0,
            Some(&raw const attributes),
        );
        LocalFree(Some(HLOCAL(descriptor.0)));
        handle
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(format!("cannot create {name}"));
    }
    #[allow(unsafe_code)]
    // SAFETY: the handle is valid and owned from here on by the File.
    let file = File::from(unsafe { StdOwnedHandle::from_raw_handle(handle.0) });
    Ok(file)
}

fn serve(pipe: File, sign_in: &dyn SignInAccess) {
    use std::os::windows::io::AsRawHandle;
    #[allow(unsafe_code)]
    // SAFETY: the pipe handle stays open for the whole call.
    let connected = unsafe {
        ConnectNamedPipe(
            windows::Win32::Foundation::HANDLE(pipe.as_raw_handle()),
            None,
        )
    };
    if let Err(error) = connected {
        // ERROR_PIPE_CONNECTED means the client was faster than us: that is fine.
        if error.code() != windows::Win32::Foundation::ERROR_PIPE_CONNECTED.to_hresult() {
            tracing::warn!(%error, "agent pipe connect failed");
            return;
        }
    }
    if !client_is_crossdesk(&pipe) {
        tracing::warn!("refused an agent client that is not the installed CrossDesk app");
        return;
    }
    let mut pipe = pipe;
    let mut desktop = DesktopFollower::default();
    while let Ok(bytes) = read_message(&mut pipe) {
        let reply = match AgentRequest::decode(&bytes) {
            Ok(AgentRequest::SignInAccess(files)) => match sign_in.save(files) {
                Ok(()) => AgentReply::Done,
                Err(error) => AgentReply::Failed(error),
            },
            Ok(request) => handle(&mut desktop, request),
            Err(error) => AgentReply::Failed(error.to_string()),
        };
        if write_message(&mut pipe, &reply.encode()).is_err() {
            break;
        }
    }
}

/// Only programs installed next to the service may use the agent. That folder is under
/// Program Files, which only administrators can change. Without this check any program
/// the user runs could click "Yes" on a UAC prompt through the agent.
fn client_is_crossdesk(pipe: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    let mut client = 0u32;
    #[allow(unsafe_code)]
    // SAFETY: the pipe handle is open for the duration of the call.
    let found = unsafe {
        GetNamedPipeClientProcessId(
            windows::Win32::Foundation::HANDLE(pipe.as_raw_handle()),
            &raw mut client,
        )
    };
    if found.is_err() {
        return false;
    }
    let Some(client_image) = token::process_image(client) else {
        return false;
    };
    let Ok(service_image) = std::env::current_exe() else {
        return false;
    };
    match (client_image.parent(), service_image.parent()) {
        (Some(client_folder), Some(service_folder)) => {
            client_image != service_image && same_path(client_folder, service_folder)
        }
        _ => false,
    }
}

/// Windows paths ignore letter case, and the two paths come from different APIs.
fn same_path(left: &Path, right: &Path) -> bool {
    left.to_string_lossy()
        .eq_ignore_ascii_case(&right.to_string_lossy())
}

fn handle(desktop: &mut DesktopFollower, request: AgentRequest) -> AgentReply {
    if let Err(error) = desktop.follow() {
        return AgentReply::Failed(error);
    }
    match request {
        AgentRequest::Capture(screen) => match gdi_capture::capture(screen) {
            Ok(bgra) => AgentReply::Frame {
                width: screen.width,
                height: screen.height,
                bgra,
            },
            Err(error) => AgentReply::Failed(error),
        },
        AgentRequest::Input { screen, event } => {
            match WindowsInput.inject(&event, &screen.to_monitor()) {
                Ok(()) => AgentReply::Done,
                Err(error) => AgentReply::Failed(error.to_string()),
            }
        }
        AgentRequest::SignInAccess(_) => AgentReply::Failed("not a desktop request".to_owned()),
    }
}
