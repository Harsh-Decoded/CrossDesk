//! Whether the user of this app is the one at the screen.
//!
//! Windows records what the whole computer plays. After "Switch user" that is what somebody else
//! hears, who never allowed it.

use windows::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTS_CONNECTSTATE_CLASS, WTS_CURRENT_SESSION, WTSActive, WTSConnectState,
    WTSFreeMemory, WTSGetActiveConsoleSessionId, WTSQuerySessionInformationW,
};
use windows::core::{PWSTR, Result as WindowsResult};

/// True also while the screen is locked, and for a user who came in over Remote Desktop.
#[allow(unsafe_code)]
pub(super) fn is_at_the_screen() -> bool {
    if let Ok(state) = state_of_this_session() {
        return state == WTSActive;
    }
    // Windows does not say it when Remote Desktop Services is off. Then nobody comes in over it, so
    // only the user at the console is left.
    let mut own = 0;
    // SAFETY: both calls only read numbers, and `own` lives longer than the call.
    unsafe {
        ProcessIdToSessionId(std::process::id(), &raw mut own).is_ok()
            && own == WTSGetActiveConsoleSessionId()
    }
}

#[allow(unsafe_code)]
fn state_of_this_session() -> WindowsResult<WTS_CONNECTSTATE_CLASS> {
    let mut answer = PWSTR::null();
    let mut length = 0;
    // SAFETY: Windows writes the address of its answer, a number for this question. It is read once
    // and then given back.
    unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSConnectState,
            &raw mut answer,
            &raw mut length,
        )?;
        let state = answer.0.cast::<WTS_CONNECTSTATE_CLASS>().read_unaligned();
        WTSFreeMemory(answer.0.cast());
        Ok(state)
    }
}
