//! Whether the screen is locked.

use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSFreeMemory, WTSINFOEXW,
    WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::core::PWSTR;

/// Of the session that this program runs in. A UAC prompt is not a lock. If Windows does not say
/// it, it is not locked.
pub(crate) fn is_locked() -> bool {
    session_flags() == Some(WTS_SESSIONSTATE_LOCK as i32)
}

fn session_flags() -> Option<i32> {
    let mut buffer = PWSTR::null();
    let mut length = 0;
    #[allow(unsafe_code)]
    // SAFETY: Windows fills both. The buffer is freed below.
    unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &raw mut buffer,
            &raw mut length,
        )
    }
    .ok()?;
    let is_complete = length as usize >= size_of::<WTSINFOEXW>();
    #[allow(unsafe_code)]
    // SAFETY: read only if the whole struct is there. Level 1 is the only one, and it says which
    // part of the union is filled. The copy needs the buffer no longer.
    unsafe {
        let info = is_complete.then(|| buffer.0.cast::<WTSINFOEXW>().read_unaligned());
        WTSFreeMemory(buffer.0.cast());
        let info = info.filter(|info| info.Level == 1)?;
        Some(info.Data.WTSInfoExLevel1.SessionFlags)
    }
}
