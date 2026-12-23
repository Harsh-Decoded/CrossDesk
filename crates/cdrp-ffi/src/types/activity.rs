//! What happened on this device.

use cdrp_presentation::{ActivityDay, ActivityKind, ActivityLog, ActivityRow};

#[uniffi::remote(Record)]
pub struct ActivityLog {
    /// Newest first.
    pub rows: Vec<ActivityRow>,
    /// The last visits and failed sign-ins. Whoever is connected now comes first.
    pub recent: Vec<ActivityRow>,
    /// Oldest first, the last one is today.
    pub days: Vec<ActivityDay>,
    /// "Time connected each day. Longest: 1 h 5 min."
    pub caption: String,
    /// "9 visits in two weeks, 3 h 24 min together."
    pub total: String,
}

#[uniffi::remote(Enum)]
pub enum ActivityKind {
    Visit,
    Failed,
    File,
    Change,
    /// A device is let in without asking from now on.
    Trusted,
}

/// One line of the log.
#[uniffi::remote(Record)]
pub struct ActivityRow {
    pub kind: ActivityKind,
    /// The entry of `Words.logFilters` that shows it.
    pub filter: String,
    /// "Today 09:14"
    pub at: String,
    /// "Today", for a log that is grouped by day.
    pub day: String,
    /// "09:14"
    pub time: String,
    /// "Visit"
    pub what: String,
    /// The name of the device, its address if it has no name, or "You".
    pub who: String,
    pub device_id: Option<String>,
    /// "See and control, without asking"
    pub note: String,
    /// "27 min" or "Connected", for visits only.
    pub long: String,
    /// `long`, or the note if there is none: for a table without details.
    pub outcome: String,
    /// What and note in one line: "Failed sign-in, wrong password".
    pub summary: String,
}

/// One day of the chart.
#[uniffi::remote(Record)]
pub struct ActivityDay {
    /// "9 Dec" or "Today"
    pub name: String,
    /// "9 Dec: 27 min" or "9 Dec: no visits"
    pub text: String,
    pub minutes: u32,
    /// How high its bar is, from 0 to 100.
    pub percent: u8,
}
