//! A file on its way to or from this device.

use std::path::Path;

use cdrp_application::ports::{TransferState, TransferUpdate};
use cdrp_domain::Platform;
use cdrp_domain::transfer::TransferDirection;
use serde::Serialize;

/// Which end of the session this device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Others are connected to this device.
    Host,
    /// This device is connected to another one.
    Viewer,
}

/// What the button beside a file does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileAction {
    Cancel,
    /// Open the folder it was saved in.
    Show,
    /// Take the line away.
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRow {
    pub id: String,
    pub session_id: String,
    pub name: String,
    /// "Coming in, 31 of 48 MB"
    pub note: String,
    /// It is still on its way.
    pub busy: bool,
    /// How much of it is done, from 0 to 100.
    pub percent: u8,
    pub action: FileAction,
    /// "Cancel", "Show" or "Close"
    pub action_label: String,
    /// Where a received file was saved.
    pub path: Option<String>,
    pub problem: bool,
}

impl FileRow {
    /// `here` is the kind of device this is.
    pub(crate) fn new(update: &TransferUpdate, side: Side, here: Platform) -> Self {
        let comes_in = matches!(
            (side, update.direction),
            (Side::Host, TransferDirection::Upload) | (Side::Viewer, TransferDirection::Download)
        );
        let done = update.state == TransferState::Completed;
        let path = update.detail.clone().filter(|_| done && comes_in);
        let action = match update.state {
            TransferState::InProgress => FileAction::Cancel,
            TransferState::Completed if path.is_some() => FileAction::Show,
            _ => FileAction::Close,
        };
        let size = || size_text(update.bytes_total);
        let note = match (update.state, comes_in) {
            (TransferState::InProgress, _) => format!(
                "{}, {}",
                if comes_in { "Coming in" } else { "Sending" },
                progress_text(update.bytes_done, update.bytes_total)
            ),
            (TransferState::Completed, true) => {
                match path.as_deref().and_then(|path| place_name(path, here)) {
                    Some(place) => format!("{}, saved in {place}", size()),
                    None => format!("{}, saved", size()),
                }
            }
            (TransferState::Completed, false) => format!("{}, sent", size()),
            (TransferState::Stopped, _) => "Stopped".to_owned(),
            (TransferState::Failed, true) => "It could not be received".to_owned(),
            (TransferState::Failed, false) => "It could not be sent".to_owned(),
        };
        Self {
            id: update.transfer_id.to_string(),
            session_id: update.session_id.to_string(),
            name: update.file_name.clone(),
            note,
            busy: update.state == TransferState::InProgress,
            percent: if done {
                100
            } else {
                percent(update.bytes_done, update.bytes_total)
            },
            action,
            action_label: match action {
                FileAction::Cancel => "Cancel",
                FileAction::Show => "Show",
                FileAction::Close => "Close",
            }
            .to_owned(),
            path,
            problem: update.state == TransferState::Failed,
        }
    }
}

fn percent(done: u64, total: u64) -> u8 {
    let percent = u128::from(done) * 100 / u128::from(total.max(1));
    u8::try_from(percent.min(100)).unwrap_or(100)
}

/// Where the person finds a saved file: its folder, or on an iPhone the app that shows it, because
/// nobody sees the name of the folder there.
fn place_name(path: &str, here: Platform) -> Option<String> {
    if here == Platform::Ios {
        return Some("Files".to_owned());
    }
    let folder = Path::new(path).parent()?.file_name()?;
    Some(folder.to_string_lossy().into_owned())
}

/// The unit for a size, with the bytes in it.
const fn unit_for(bytes: u64) -> (u64, &'static str) {
    match bytes {
        0..1_000 => (1, "bytes"),
        1_000..1_000_000 => (1_000, "KB"),
        1_000_000..1_000_000_000 => (1_000_000, "MB"),
        _ => (1_000_000_000, "GB"),
    }
}

/// "84", or "8.4" below ten. Rounded down, so that a file is never shown as complete too early.
fn count_of(bytes: u64, unit: u64) -> String {
    let tenths = u128::from(bytes) * 10 / u128::from(unit);
    match (tenths / 10, tenths % 10) {
        (whole @ 0..10, rest @ 1..) => format!("{whole}.{rest}"),
        (whole, _) => whole.to_string(),
    }
}

/// "84 KB"
pub(crate) fn size_text(bytes: u64) -> String {
    if bytes == 1 {
        return "1 byte".to_owned();
    }
    let (unit, name) = unit_for(bytes);
    format!("{} {name}", count_of(bytes, unit))
}

/// "31 of 48 MB"
fn progress_text(done: u64, total: u64) -> String {
    let (unit, _) = unit_for(total);
    format!("{} of {}", count_of(done, unit), size_text(total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{SessionId, TransferId};

    fn shown(update: &TransferUpdate, side: Side) -> FileRow {
        FileRow::new(update, side, Platform::Linux)
    }

    fn update(direction: TransferDirection, state: TransferState) -> TransferUpdate {
        TransferUpdate {
            session_id: SessionId::new(),
            transfer_id: TransferId::new(),
            file_name: "floor-plan.pdf".to_owned(),
            direction,
            bytes_done: 31_000_000,
            bytes_total: 48_000_000,
            state,
            detail: None,
        }
    }

    #[test]
    fn a_file_on_its_way_can_be_cancelled() {
        let upload = update(TransferDirection::Upload, TransferState::InProgress);
        let here = shown(&upload, Side::Host);
        assert_eq!(here.note, "Coming in, 31 of 48 MB");
        assert_eq!(here.percent, 64);
        assert_eq!((here.busy, here.action_label.as_str()), (true, "Cancel"));

        let there = shown(&upload, Side::Viewer);
        assert_eq!(there.note, "Sending, 31 of 48 MB");
    }

    #[test]
    fn a_received_file_can_be_shown() {
        let saved = TransferUpdate {
            detail: Some("/home/ana/Downloads/CrossDesk/floor-plan.pdf".to_owned()),
            ..update(TransferDirection::Upload, TransferState::Completed)
        };
        let row = shown(&saved, Side::Host);
        assert_eq!(row.note, "48 MB, saved in CrossDesk");
        assert_eq!((row.action, row.percent), (FileAction::Show, 100));
        assert_eq!(row.path, saved.detail);
    }

    #[test]
    fn an_iphone_names_the_app_that_shows_the_file() {
        let saved = TransferUpdate {
            detail: Some("/var/mobile/Documents/floor-plan.pdf".to_owned()),
            ..update(TransferDirection::Download, TransferState::Completed)
        };
        let row = FileRow::new(&saved, Side::Viewer, Platform::Ios);
        assert_eq!(row.note, "48 MB, saved in Files");
    }

    #[test]
    fn a_sent_file_has_nothing_to_show() {
        let sent = update(TransferDirection::Download, TransferState::Completed);
        let row = shown(&sent, Side::Host);
        assert_eq!(row.note, "48 MB, sent");
        assert_eq!((row.action, row.path), (FileAction::Close, None));
    }

    #[test]
    fn only_a_failure_is_a_problem() {
        let ended = |state| {
            let technical = TransferUpdate {
                detail: Some("transport error: reset".to_owned()),
                ..update(TransferDirection::Upload, state)
            };
            shown(&technical, Side::Host)
        };
        let stopped = ended(TransferState::Stopped);
        assert_eq!((stopped.note.as_str(), stopped.problem), ("Stopped", false));
        let failed = ended(TransferState::Failed);
        assert_eq!(failed.note, "It could not be received");
        assert!(failed.problem && failed.path.is_none());
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(size_text(0), "0 bytes");
        assert_eq!(size_text(1), "1 byte");
        assert_eq!(size_text(999), "999 bytes");
        assert_eq!(size_text(84_300), "84 KB");
        assert_eq!(size_text(1_250_000), "1.2 MB");
        assert_eq!(size_text(2_000_000_000), "2 GB");
        assert_eq!(progress_text(400_000, 1_200_000), "0.4 of 1.2 MB");
        assert_eq!(progress_text(11_990_000, 12_000_000), "11 of 12 MB");
        assert_eq!(percent(0, 0), 0);
    }
}
