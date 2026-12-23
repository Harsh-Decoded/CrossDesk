//! What happened on this device: the log, the last visits, and the time connected on each day.

use cdrp_application::ports::{AuditKind, AuditRecord, ChangedSetting};
use cdrp_domain::{AuthMethod, SessionId};
use serde::Serialize;

use crate::devices::address_text;
use crate::time::{LocalClock, Moment, short_duration};
use crate::transfers::{size_text, with_thousands};
use crate::words::{all_rights, main_rights};

const DAY_SECONDS: u64 = 24 * 60 * 60;
/// Days in the chart.
const CHART_DAYS: u64 = 14;
/// Visits and failed sign-ins on the page of this device.
const RECENT_ROWS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    Visit,
    Failed,
    File,
    Change,
    /// A device is let in without asking from now on.
    Trusted,
}

impl ActivityKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Visit => "Visit",
            Self::Failed => "Failed sign-in",
            Self::File => "File",
            Self::Change => "Settings changed",
            Self::Trusted => "Allowed always",
        }
    }

    /// Its entry in [`crate::Words::log_filters`].
    const fn filter(self) -> &'static str {
        match self {
            Self::Visit => "visit",
            Self::Failed => "failed",
            Self::File => "file",
            Self::Change | Self::Trusted => "change",
        }
    }
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    pub kind: ActivityKind,
    /// The entry of `Words::log_filters` that shows it.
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDay {
    /// "9 Dec" or "Today"
    pub name: String,
    /// "9 Dec: 27 min" or "9 Dec: no visits"
    pub text: String,
    pub minutes: u32,
    /// How high its bar is, from 0 to 100.
    pub percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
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

/// Where the log looks up what its lines do not say.
pub(crate) struct ActivitySources<'a> {
    pub clock: &'a dyn LocalClock,
    /// People who are connected now.
    pub live: &'a [SessionId],
    /// The name of a device, by its ID.
    pub name_of: &'a dyn Fn(&str) -> Option<String>,
}

/// A line of the log and, for a visit, when it ended.
struct Entry<'a> {
    record: &'a AuditRecord,
    ended_unix: Option<u64>,
}

impl ActivityLog {
    /// `records` are sorted with the newest first, as the log is read.
    pub(crate) fn new(records: &[AuditRecord], sources: &ActivitySources<'_>) -> Self {
        let entries = with_ends(records);
        let rows: Vec<(bool, ActivityRow)> = entries
            .iter()
            .rev()
            .map(|entry| (entry.is_live(sources), entry.row(sources)))
            .collect();

        let watched = [ActivityKind::Visit, ActivityKind::Failed];
        let mut recent: Vec<&(bool, ActivityRow)> = rows
            .iter()
            .filter(|(_, row)| watched.contains(&row.kind))
            .collect();
        recent.sort_by_key(|(live, _)| !live);
        let recent = recent
            .into_iter()
            .take(RECENT_ROWS)
            .map(|(_, row)| row.clone())
            .collect();

        let chart = Chart::new(&entries, sources);
        Self {
            recent,
            rows: rows.into_iter().map(|(_, row)| row).collect(),
            caption: chart.caption(),
            total: chart.total(),
            days: chart.days,
        }
    }
}

/// Finds the end of every visit. The entries have the oldest first, without the lines that only
/// tell an end.
fn with_ends(records: &[AuditRecord]) -> Vec<Entry<'_>> {
    let mut entries: Vec<Entry<'_>> = Vec::new();
    for record in records.iter().rev() {
        if record.kind != AuditKind::SessionEnded {
            entries.push(Entry {
                record,
                ended_unix: None,
            });
            continue;
        }
        let visit = entries.iter_mut().rev().find(|entry| {
            entry.record.kind == AuditKind::SessionStarted
                && entry.ended_unix.is_none()
                // Lines from before 1.4.0 do not name the session.
                && match (&entry.record.session, &record.session) {
                    (Some(started), Some(ended)) => started == ended,
                    _ => entry.record.device == record.device,
                }
        });
        if let Some(visit) = visit {
            visit.ended_unix = Some(record.unix_time);
        }
    }
    entries
}

impl Entry<'_> {
    fn is_live(&self, sources: &ActivitySources<'_>) -> bool {
        self.record.kind == AuditKind::SessionStarted
            && self.ended_unix.is_none()
            && self
                .record
                .session
                .is_some_and(|session| sources.live.contains(&session))
    }

    /// How long someone was connected. Unknown if the app was stopped during the visit.
    fn seconds(&self, sources: &ActivitySources<'_>) -> Option<u64> {
        let end = if self.is_live(sources) {
            Some(sources.clock.now())
        } else {
            self.ended_unix
        };
        end.map(|end| end.saturating_sub(self.record.unix_time))
    }

    fn row(&self, sources: &ActivitySources<'_>) -> ActivityRow {
        let record = self.record;
        let kind = match record.kind {
            AuditKind::SessionStarted | AuditKind::SessionEnded | AuditKind::ScreenNotShared => {
                ActivityKind::Visit
            }
            AuditKind::AuthenticationFailed => ActivityKind::Failed,
            AuditKind::FileReceived | AuditKind::FileSent => ActivityKind::File,
            AuditKind::DeviceTrusted => ActivityKind::Trusted,
            AuditKind::PermissionsChanged
            | AuditKind::DeviceRevoked
            | AuditKind::SettingsChanged
            | AuditKind::Other => ActivityKind::Change,
        };
        let long = if self.is_live(sources) {
            "Connected".to_owned()
        } else {
            self.seconds(sources)
                .map(short_duration)
                .unwrap_or_default()
        };
        let note = note(record);
        let what = files_label(record).unwrap_or(kind.label());
        let moment = Moment::new(sources.clock, record.unix_time);
        ActivityRow {
            kind,
            filter: kind.filter().to_owned(),
            at: moment.in_log(),
            day: moment.day_in_log(),
            time: moment.clock_time(),
            what: what.to_owned(),
            who: who(record, sources),
            device_id: record.device.clone(),
            outcome: if long.is_empty() { &note } else { &long }.clone(),
            summary: match (kind, note.is_empty()) {
                (_, true) => what.to_owned(),
                (ActivityKind::Visit, false) => note.clone(),
                (_, false) => format!("{what}, {}", start_small(&note)),
            },
            note,
            long,
        }
    }
}

fn who(record: &AuditRecord, sources: &ActivitySources<'_>) -> String {
    if let Some(name) = &record.name {
        return name.clone();
    }
    if let Some(device) = &record.device {
        return (sources.name_of)(device).unwrap_or_else(|| device.clone());
    }
    match (&record.address, record.kind) {
        (Some(address), _) => address_text(address, None),
        (None, AuditKind::SettingsChanged) => "You".to_owned(),
        (None, _) => "Unknown device".to_owned(),
    }
}

fn note(record: &AuditRecord) -> String {
    let note = match record.kind {
        AuditKind::SessionStarted => match (record.permissions, record.method) {
            (Some(permissions), Some(method)) => {
                format!("{}, {}", main_rights(permissions), how(method))
            }
            _ => String::new(),
        },
        AuditKind::PermissionsChanged => record
            .permissions
            .map(|now| format!("Now {}", start_small(&all_rights(now))))
            .unwrap_or_default(),
        AuditKind::ScreenNotShared => "The screen was not shared".to_owned(),
        AuditKind::AuthenticationFailed => match record.method {
            Some(AuthMethod::Password) => "Wrong password".to_owned(),
            Some(_) => "Not let in".to_owned(),
            None => String::new(),
        },
        AuditKind::DeviceTrusted => "Let in without asking".to_owned(),
        AuditKind::DeviceRevoked => "Asks again".to_owned(),
        AuditKind::FileReceived | AuditKind::FileSent => files_note(record),
        AuditKind::SettingsChanged => record.setting.map(setting_name).unwrap_or_default(),
        AuditKind::SessionEnded | AuditKind::Other => String::new(),
    };
    // Lines from before 1.4.0 have a sentence instead.
    if note.is_empty() {
        record.detail.clone()
    } else {
        note
    }
}

fn has_several_files(record: &AuditRecord) -> bool {
    record.files.is_some_and(|files| files > 1)
}

fn files_label(record: &AuditRecord) -> Option<&'static str> {
    match (record.kind, has_several_files(record)) {
        (AuditKind::FileReceived, false) => Some("File received"),
        (AuditKind::FileReceived, true) => Some("Files received"),
        (AuditKind::FileSent, false) => Some("File sent"),
        (AuditKind::FileSent, true) => Some("Files sent"),
        _ => None,
    }
}

/// "84 KB" or "12 files, 48 MB"
fn files_note(record: &AuditRecord) -> String {
    let size = record.bytes.map(size_text).unwrap_or_default();
    match record.files {
        Some(files) if files > 1 => format!("{} files, {size}", with_thousands(files)),
        _ => size,
    }
}

const fn how(method: AuthMethod) -> &'static str {
    match method {
        AuthMethod::TrustedDevice => "without asking",
        AuthMethod::Password => "with the password",
        AuthMethod::Attended => "you allowed it",
    }
}

fn setting_name(setting: ChangedSetting) -> String {
    match setting {
        ChangedSetting::Access => "Who can connect",
        ChangedSetting::Password => "Password",
        ChangedSetting::Clipboard => "Share the clipboard",
        ChangedSetting::Files => "Send and receive files",
        ChangedSetting::Sound => "Share the sound",
        ChangedSetting::DeviceName => "Name shown to others",
        ChangedSetting::SignInAccess => "Connect before anyone signs in",
    }
    .to_owned()
}

/// "Wrong password" inside a sentence: "wrong password".
fn start_small(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The time people were connected on each of the last days.
struct Chart {
    days: Vec<ActivityDay>,
    visits: usize,
    seconds: u64,
    longest: u64,
}

impl Chart {
    fn new(entries: &[Entry<'_>], sources: &ActivitySources<'_>) -> Self {
        let clock = sources.clock;
        let today = clock.local(clock.now());
        // Counting back from noon finds every day, also when the clock is changed for the summer.
        let noon = (clock.now() + DAY_SECONDS / 2)
            .saturating_sub(u64::from(today.hour) * 60 * 60 + u64::from(today.minute) * 60);

        let mut chart = Self {
            days: Vec::new(),
            visits: 0,
            seconds: 0,
            longest: 0,
        };
        let mut seconds_of_days = Vec::new();
        for days_ago in (0..CHART_DAYS).rev() {
            let moment = noon.saturating_sub(days_ago * DAY_SECONDS);
            let day = clock.local(moment).day_number();
            let visits: Vec<u64> = entries
                .iter()
                .filter(|entry| entry.record.kind == AuditKind::SessionStarted)
                .filter(|entry| clock.local(entry.record.unix_time).day_number() == day)
                .map(|entry| entry.seconds(sources).unwrap_or_default())
                .collect();
            let seconds: u64 = visits.iter().sum();
            chart.visits += visits.len();
            chart.seconds += seconds;
            chart.longest = chart.longest.max(seconds);
            seconds_of_days.push((
                Moment::new(clock, moment).day_in_chart(),
                visits.len(),
                seconds,
            ));
        }
        for (name, visits, seconds) in seconds_of_days {
            let length = match visits {
                0 => "no visits".to_owned(),
                _ => start_small(&short_duration(seconds)),
            };
            chart.days.push(ActivityDay {
                text: format!("{name}: {length}"),
                name,
                minutes: u32::try_from(seconds / 60).unwrap_or(u32::MAX),
                percent: u8::try_from(seconds * 100 / chart.longest.max(1)).unwrap_or(100),
            });
        }
        chart
    }

    fn caption(&self) -> String {
        match self.visits {
            0 => "Time connected each day. No visits in two weeks.".to_owned(),
            _ => format!(
                "Time connected each day. Longest: {}.",
                start_small(&short_duration(self.longest))
            ),
        }
    }

    fn total(&self) -> String {
        let length = start_small(&short_duration(self.seconds));
        match self.visits {
            0 => "No visits in two weeks.".to_owned(),
            1 => format!("1 visit in two weeks, {length}."),
            visits => format!("{visits} visits in two weeks, {length} together."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::tests::fingerprint;
    use crate::time::tests::{NOW, StoppedClock};
    use cdrp_application::ports::AuditEvent;
    use cdrp_domain::transfer::TransferDirection::{Download, Upload};
    use cdrp_domain::{CloseReason, Permission, PermissionSet};

    const MINUTE: u64 = 60;

    fn started(session_id: SessionId, minutes_ago: u64) -> AuditRecord {
        AuditRecord::from_event(
            AuditEvent::SessionStarted {
                session_id,
                viewer: fingerprint(1),
                viewer_name: "Ana's laptop".to_owned(),
                address: "192.168.1.77:5000".to_owned(),
                method: AuthMethod::TrustedDevice,
                permissions: PermissionSet::view_only().with(Permission::ControlInput),
            },
            NOW - minutes_ago * MINUTE,
        )
    }

    fn ended(session_id: SessionId, minutes_ago: u64) -> AuditRecord {
        AuditRecord::from_event(
            AuditEvent::SessionEnded {
                session_id,
                viewer: fingerprint(1),
                viewer_name: "Ana's laptop".to_owned(),
                reason: CloseReason::ViewerDisconnected,
            },
            NOW - minutes_ago * MINUTE,
        )
    }

    fn wrong_password(minutes_ago: u64) -> AuditRecord {
        AuditRecord::from_event(
            AuditEvent::AuthenticationFailed {
                address: "203.0.113.77:4000".to_owned(),
                method: AuthMethod::Password,
            },
            NOW - minutes_ago * MINUTE,
        )
    }

    /// `records` with the oldest first, because that is easier to read.
    fn activity(records: &[AuditRecord], live: &[SessionId]) -> ActivityLog {
        let newest_first: Vec<AuditRecord> = records.iter().rev().cloned().collect();
        ActivityLog::new(
            &newest_first,
            &ActivitySources {
                clock: &StoppedClock(NOW),
                live,
                name_of: &|id| (id == "OLD").then(|| "Front desk PC".to_owned()),
            },
        )
    }

    #[test]
    fn a_visit_is_one_line_with_its_length() {
        let id = SessionId::new();
        let activity = activity(&[started(id, 91), ended(id, 64)], &[]);
        assert_eq!(activity.rows.len(), 1);
        let visit = &activity.rows[0];
        assert_eq!(visit.at, "Today 09:14");
        assert_eq!(visit.what, "Visit");
        assert_eq!(visit.who, "Ana's laptop");
        assert_eq!(visit.note, "See and control, without asking");
        assert_eq!(visit.long, "27 min");
        assert_eq!(visit.outcome, "27 min");
        assert_eq!(visit.summary, "See and control, without asking");
        assert_eq!(
            visit.device_id,
            Some(fingerprint(1).device_id().to_string())
        );
    }

    #[test]
    fn two_visits_of_one_device_at_the_same_time_keep_their_own_ends() {
        let (first, second) = (SessionId::new(), SessionId::new());
        let records = [
            started(first, 60),
            started(second, 50),
            ended(first, 30),
            ended(second, 10),
        ];
        let lengths: Vec<String> = activity(&records, &[])
            .rows
            .into_iter()
            .map(|row| row.long)
            .collect();
        assert_eq!(lengths, ["40 min", "30 min"]);
    }

    #[test]
    fn who_is_connected_now_comes_first() {
        let (live, past) = (SessionId::new(), SessionId::new());
        let records = [
            started(live, 30),
            started(past, 20),
            ended(past, 10),
            wrong_password(5),
        ];
        let recent: Vec<String> = activity(&records, &[live])
            .recent
            .into_iter()
            .map(|row| row.outcome)
            .collect();
        assert_eq!(recent, ["Connected", "Wrong password", "10 min"]);
    }

    #[test]
    fn a_visit_cut_off_by_a_stopped_app_has_no_length() {
        let activity = activity(&[started(SessionId::new(), 30)], &[]);
        assert_eq!(activity.rows[0].long, "");
        assert_eq!(activity.days[13].text, "Today: under 1 min");
    }

    #[test]
    fn a_right_that_changes_during_a_visit_is_a_line_of_its_own() {
        let id = SessionId::new();
        let changed = AuditRecord::from_event(
            AuditEvent::PermissionsChanged {
                session_id: id,
                viewer: fingerprint(1),
                viewer_name: "Ana's laptop".to_owned(),
                permissions: PermissionSet::view_only().with(Permission::Sound),
            },
            NOW - 20 * MINUTE,
        );
        let rows = activity(&[started(id, 30), changed, ended(id, 10)], &[]).rows;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].who, "Ana's laptop");
        assert_eq!(rows[0].summary, "Settings changed, now see and hear");
        assert_eq!(rows[1].long, "20 min");
    }

    #[test]
    fn a_failed_sign_in_shows_where_it_came_from() {
        let row = activity(&[wrong_password(1)], &[]).rows.remove(0);
        assert_eq!(row.kind, ActivityKind::Failed);
        assert_eq!(row.who, "203.0.113.77");
        assert_eq!(row.summary, "Failed sign-in, wrong password");
    }

    #[test]
    fn files_settings_and_trust_are_told_in_words() {
        let event = |event| {
            activity(&[AuditRecord::from_event(event, NOW)], &[])
                .rows
                .remove(0)
        };
        let name = || "Front desk PC".to_owned();
        let moved = |direction, files| {
            let row = event(AuditEvent::FilesMoved {
                viewer: fingerprint(1),
                viewer_name: name(),
                direction,
                files,
                bytes: 84_000,
            });
            assert_eq!(row.filter, "file");
            row.summary
        };
        assert_eq!(moved(Upload, 1), "File received, 84 KB");
        assert_eq!(moved(Upload, 34), "Files received, 34 files, 84 KB");
        assert_eq!(moved(Download, 1), "File sent, 84 KB");
        assert_eq!(moved(Download, 9_800), "Files sent, 9,800 files, 84 KB");

        let setting = event(AuditEvent::SettingsChanged {
            setting: ChangedSetting::Access,
        });
        assert_eq!(setting.who, "You");
        assert_eq!(setting.summary, "Settings changed, who can connect");

        let trusted = event(AuditEvent::DeviceTrusted {
            device: fingerprint(1),
            name: name(),
        });
        assert_eq!(trusted.what, "Allowed always");
        assert_eq!(trusted.filter, "change");

        let revoked = event(AuditEvent::DeviceRevoked {
            device: fingerprint(1),
            name: name(),
        });
        assert_eq!(
            (revoked.who.as_str(), revoked.note.as_str()),
            ("Front desk PC", "Asks again")
        );
    }

    #[test]
    fn lines_of_older_versions_are_still_shown() {
        let old = |kind, minutes_ago: u64, detail: &str| AuditRecord {
            device: Some("OLD".to_owned()),
            detail: detail.to_owned(),
            ..AuditRecord::new(kind, NOW - minutes_ago * MINUTE)
        };
        let records = [
            old(AuditKind::SessionStarted, 40, "Allowed: see"),
            old(AuditKind::SessionEnded, 28, "viewer disconnected"),
        ];
        let activity = activity(&records, &[]);
        assert_eq!(activity.rows.len(), 1);
        assert_eq!(activity.rows[0].who, "Front desk PC");
        assert_eq!(activity.rows[0].note, "Allowed: see");
        assert_eq!(activity.rows[0].long, "12 min");
    }

    #[test]
    fn the_chart_has_two_weeks_and_the_longest_day_is_full() {
        let day = 24 * 60;
        let ids = [SessionId::new(), SessionId::new(), SessionId::new()];
        let records = [
            started(ids[0], 14 * day),
            ended(ids[0], 14 * day - 5),
            started(ids[1], 4 * day),
            ended(ids[1], 4 * day - 65),
            started(ids[2], 40),
            ended(ids[2], 27),
        ];
        let activity = activity(&records, &[]);
        assert_eq!(activity.days.len(), 14);
        assert_eq!(activity.days[0].text, "9 Dec: no visits");
        assert_eq!(activity.days[9].text, "18 Dec: 1 h 5 min");
        assert_eq!(activity.days[9].percent, 100);
        assert_eq!(activity.days[13].name, "Today");
        assert_eq!(activity.days[13].percent, 20);
        assert_eq!(
            activity.caption,
            "Time connected each day. Longest: 1 h 5 min."
        );
        assert_eq!(
            activity.total,
            "2 visits in two weeks, 1 h 18 min together."
        );
    }

    #[test]
    fn an_empty_log_is_no_problem() {
        let activity = activity(&[], &[]);
        assert!(activity.rows.is_empty() && activity.recent.is_empty());
        assert_eq!(activity.total, "No visits in two weeks.");
        assert_eq!(activity.days.len(), 14);
    }
}
