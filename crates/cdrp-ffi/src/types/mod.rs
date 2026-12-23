//! Plain data for Kotlin and Swift, one file per subject.
//!
//! Most of it is what `cdrp_presentation` and `cdrp_app` already have. `uniffi::remote` needs
//! their fields written down once more, and the compiler refuses a field that is missing or
//! wrong. The comments go into the Kotlin and Swift code, where the screens are written.

mod activity;
mod devices;
mod files;
mod input;
mod look;
mod media;
mod overview;
mod people;
mod session;
mod time;
mod words;

pub use devices::{Announcement, Found};
pub use input::{FfiInputEvent, FfiMouseButton};
pub use media::{FfiFrame, FfiMonitor};
