//! The way Windows writes down a time.

use windows::Win32::Foundation::FILETIME;

/// Windows counts from 1601 on, in steps of 100 nanoseconds.
const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
const STEPS_PER_SECOND: u64 = 10_000_000;

/// `None` for times that are too far away.
pub(crate) fn file_time(unix_time: u64) -> Option<FILETIME> {
    let seconds = unix_time.checked_add(SECONDS_FROM_1601_TO_1970)?;
    let steps = seconds.checked_mul(STEPS_PER_SECOND)?;
    Some(FILETIME {
        dwLowDateTime: (steps & u64::from(u32::MAX)) as u32,
        dwHighDateTime: (steps >> 32) as u32,
    })
}
