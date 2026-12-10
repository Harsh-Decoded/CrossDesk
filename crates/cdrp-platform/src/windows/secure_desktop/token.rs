//! Process tokens: who a process runs as.

use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    TOKEN_USER, TokenUser, WinLocalSystemSid,
};
use windows::Win32::System::RemoteDesktop::WTSQueryUserToken;

use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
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

/// True when the kernel object behind `handle` (the agent pipe) is owned by LocalSystem.
///
/// Only SYSTEM can create an object owned by SYSTEM, so this proves who made the pipe.
/// Opening the server process to ask who it runs as does not work: Windows denies a
/// normal user any access to a SYSTEM process.
pub(crate) fn owner_is_local_system(handle: HANDLE) -> bool {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    #[allow(unsafe_code)]
    // SAFETY: both out pointers are locals; `owner` points into `descriptor`, which is
    // freed only after the last use of `owner`.
    unsafe {
        let status = GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        );
        if status != ERROR_SUCCESS {
            return false;
        }
        let system = IsWellKnownSid(owner, WinLocalSystemSid).as_bool();
        LocalFree(Some(HLOCAL(descriptor.0)));
        system
    }
}
