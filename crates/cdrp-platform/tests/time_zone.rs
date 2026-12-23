//! The time zone can change while the app runs. In a file of its own, because the test changes the
//! environment of its whole process.
#![cfg(target_os = "linux")]

use cdrp_platform::SystemClock;
use cdrp_presentation::LocalClock;

const NOON: u64 = 1_797_940_800;

fn hour_in(zone: &str) -> u8 {
    // SAFETY: this process has only this one test, so nothing else reads the environment now.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("TZ", zone);
    }
    SystemClock.local(NOON).hour
}

#[test]
fn a_new_time_zone_counts_at_once() {
    assert_eq!(hour_in("UTC0"), 12);
    assert_eq!(hour_in("JST-9"), 21);
}
