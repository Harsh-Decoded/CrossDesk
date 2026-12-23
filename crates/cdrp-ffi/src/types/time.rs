//! What the clock of the phone says.

use cdrp_presentation::LocalTime;

/// A moment on the clock on the wall.
#[uniffi::remote(Record)]
pub struct LocalTime {
    pub year: i32,
    /// 1 to 12
    pub month: u8,
    /// 1 to 31
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}
