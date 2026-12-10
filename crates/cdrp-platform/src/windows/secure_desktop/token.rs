//! Process tokens: who a process runs as.

use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    GetTokenInformation, IsWellKnownSid, TOKEN_QUERY, TOKEN_USER, TokenUser, WinLocalSystemSid,
};
use windows::Win32::System::RemoteDesktop::WTSQueryUserToken;

use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

/// An open handle that is closed when dropped.
pub(crate) struct OwnedHandle(pub HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: the handle is owned by this value and not used afterwards.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Reads the TOKEN_USER of a token into an aligned buffer and calls `use_sid` with it.
fn with_token_user<T>(token: HANDLE, use_sid: impl FnOnce(&TOKEN_USER) -> Option<T>) -> Option<T> {
    let mut needed = 0u32;
    #[allow(unsafe_code)]
    // SAFETY: a size query with no buffer.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &raw mut needed) };
    let words = (needed as usize).div_ceil(size_of::<usize>());
    let mut buffer = vec![0usize; words.max(1)];
    #[allow(unsafe_code)]
    // SAFETY: the buffer is large enough (size from the query above) and pointer-aligned.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            (buffer.len() * size_of::<usize>()) as u32,
            &raw mut needed,
        )
        .ok()?;
        use_sid(&*buffer.as_ptr().cast::<TOKEN_USER>())
    }
}

/// The SID (as `S-1-5-21-…`) of the user signed in to `session`, if any.
pub(crate) fn session_user_sid(session: u32) -> Option<String> {
    let mut token = HANDLE::default();
    #[allow(unsafe_code)]
    // SAFETY: plain Win32 call; requires SYSTEM, which the agent and service are.
    unsafe { WTSQueryUserToken(session, &raw mut token) }.ok()?;
    let token = OwnedHandle(token);
    with_token_user(token.0, |user| {
        let mut text = PWSTR::null();
        #[allow(unsafe_code)]
        // SAFETY: the SID lives in the token buffer; the returned string is freed below.
        unsafe {
            ConvertSidToStringSidW(user.User.Sid, &raw mut text).ok()?;
            let sid = text.to_string().ok();
            LocalFree(Some(HLOCAL(text.0.cast())));
            sid
        }
    })
}

/// Full path of the program file of process `process_id`.
pub(crate) fn process_image(process_id: u32) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    #[allow(unsafe_code)]
    // SAFETY: the buffer outlives the call and its length is passed; the handle is closed.
    unsafe {
        let process =
            OwnedHandle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?);
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
        .ok()?;
    }
    let path = String::from_utf16(path.get(..length as usize)?).ok()?;
    Some(PathBuf::from(path))
}

/// True when process `process_id` runs as LocalSystem.
pub(crate) fn process_is_local_system(process_id: u32) -> bool {
    #[allow(unsafe_code)]
    // SAFETY: plain Win32 calls; handles are closed by OwnedHandle.
    let token = unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) else {
            return false;
        };
        let process = OwnedHandle(process);
        let mut token = HANDLE::default();
        if OpenProcessToken(process.0, TOKEN_QUERY, &raw mut token).is_err() {
            return false;
        }
        OwnedHandle(token)
    };
    with_token_user(token.0, |user| {
        #[allow(unsafe_code)]
        // SAFETY: the SID lives in the token buffer for the duration of the call.
        let system = unsafe { IsWellKnownSid(user.User.Sid, WinLocalSystemSid) };
        Some(system.as_bool())
    })
    .unwrap_or(false)
}
