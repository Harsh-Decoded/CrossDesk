//! The time on this computer, in the time zone of its user.

use std::time::{SystemTime, UNIX_EPOCH};

use cdrp_presentation::{LocalClock, LocalTime};

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl LocalClock for SystemClock {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_secs())
            .unwrap_or(0)
    }

    fn local(&self, unix_time: u64) -> LocalTime {
        local_time(unix_time).unwrap_or(LocalTime {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
        })
    }
}

#[cfg(target_os = "linux")]
fn local_time(unix_time: u64) -> Option<LocalTime> {
    #[allow(unsafe_code)]
    // SAFETY: the C library declares it like this.
    unsafe extern "C" {
        /// Looks up the time zone again. `localtime_r` alone keeps the one of its first call, and
        /// this app can run for weeks.
        fn tzset();
    }

    let seconds = libc::time_t::try_from(unix_time).ok()?;
    let mut parts = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: both pointers are valid for the whole call. `parts` is only read when the call
    // says that it has filled it. The C library locks the time zone in both calls.
    #[allow(unsafe_code)]
    let parts = unsafe {
        tzset();
        if libc::localtime_r(&raw const seconds, parts.as_mut_ptr()).is_null() {
            return None;
        }
        parts.assume_init()
    };
    Some(LocalTime {
        year: parts.tm_year + 1900,
        month: u8::try_from(parts.tm_mon + 1).ok()?,
        day: u8::try_from(parts.tm_mday).ok()?,
        hour: u8::try_from(parts.tm_hour).ok()?,
        minute: u8::try_from(parts.tm_min).ok()?,
    })
}

#[cfg(target_os = "windows")]
fn local_time(unix_time: u64) -> Option<LocalTime> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

    /// Windows counts from 1601 on, in steps of 100 nanoseconds.
    const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
    const STEPS_PER_SECOND: u64 = 10_000_000;

    let steps = unix_time
        .checked_add(SECONDS_FROM_1601_TO_1970)?
        .checked_mul(STEPS_PER_SECOND)?;
    let file_time = FILETIME {
        dwLowDateTime: (steps & u64::from(u32::MAX)) as u32,
        dwHighDateTime: (steps >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: every pointer is valid for the whole call.
    #[allow(unsafe_code)]
    unsafe {
        FileTimeToSystemTime(&raw const file_time, &raw mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &raw const utc, &raw mut local).ok()?;
    }
    Some(LocalTime {
        year: i32::from(local.wYear),
        month: u8::try_from(local.wMonth).ok()?,
        day: u8::try_from(local.wDay).ok()?,
        hour: u8::try_from(local.wHour).ok()?,
        minute: u8::try_from(local.wMinute).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_local_day_is_at_most_one_day_away_from_utc() {
        const DAY: u64 = 24 * 60 * 60;
        for day in [0, 11_016, 20_810] {
            let noon = day * DAY + DAY / 2;
            let local = SystemClock.local(noon);
            let far = local.day_number() - i64::try_from(day).unwrap();
            assert!(far.abs() <= 1, "{local:?}");
            // Time zones are whole quarters of an hour apart.
            assert_eq!(local.minute % 15, 0);
        }
        assert!(SystemClock.now() > 20_000 * DAY);
    }
}
