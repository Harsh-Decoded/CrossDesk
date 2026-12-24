//! A file on its way to or from this device.

use std::path::Path;

use cdrp_application::ports::{PasteProblem, TransferState, TransferUpdate};
use cdrp_domain::copied_files::MAX_COPIED_ENTRIES;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{Platform, SessionId};
use serde::Serialize;

use crate::brand::Brand;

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
    /// Only on phones: paste the chosen files on the other device.
    Paste,
    /// Only on phones: save what was copied on the other device.
    Save,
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
    /// "floor-plan.pdf", or "Plans and 2 more" for a paste.
    pub name: String,
    /// "Coming in, 31 of 48 MB"
    pub note: String,
    /// "Keep CrossDesk open until this is done."
    pub hint: Option<String>,
    /// It is still on its way.
    pub busy: bool,
    /// How much of it is done, from 0 to 100.
    pub percent: u8,
    pub action: FileAction,
    /// "Cancel", "Paste", "Save", "Show" or "Close"
    pub action_label: String,
    /// Where received files were saved.
    pub paths: Vec<String>,
    pub problem: bool,
    /// Nobody needs the line any more, so it goes away by itself. Only the person who pasted knows
    /// where the files are.
    pub over: bool,
}

impl FileRow {
    /// `here` is the kind of device this is.
    pub(crate) fn new(update: &TransferUpdate, side: Side, brand: &Brand, here: Platform) -> Self {
        let comes_in = matches!(
            (side, update.direction),
            (Side::Host, TransferDirection::Upload) | (Side::Viewer, TransferDirection::Download)
        );
        let done = update.state == TransferState::Completed;
        let is_paste = update.pasted_with.is_some();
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
                match path
                    .as_deref()
                    .and_then(|path| place_name(path, brand, here))
                {
                    Some(place) => format!("{}, saved in {place}", size()),
                    None => format!("{}, saved", size()),
                }
            }
            (TransferState::Completed, false) => format!("{}, sent", size()),
            (TransferState::Stopped, _) => "Stopped".to_owned(),
            (TransferState::Failed, _) if is_paste => {
                "Not everything arrived. Copy and paste it again.".to_owned()
            }
            (TransferState::Failed, true) => "It could not be received".to_owned(),
            (TransferState::Failed, false) => "It could not be sent".to_owned(),
        };
        let busy = update.state == TransferState::InProgress;
        // A phone stops apps that nobody sees, except while others are connected to it.
        let must_stay_open = busy && side == Side::Viewer && here.is_phone();
        Self {
            id: update.transfer_id.to_string(),
            session_id: update.session_id.to_string(),
            name: title_of(&update.file_name, update.pasted_with.unwrap_or(0)),
            note,
            hint: must_stay_open.then(|| format!("Keep {} open until this is done.", brand.name)),
            busy,
            percent: if done {
                100
            } else {
                percent(update.bytes_done, update.bytes_total)
            },
            action,
            action_label: label_of(action),
            paths: path.into_iter().collect(),
            problem: update.state == TransferState::Failed,
            over: done && is_paste,
        }
    }

    /// There is one line for this in a session, however often somebody tries.
    pub fn paste_problem_id(session: SessionId) -> String {
        format!("paste-problem-{session}")
    }

    /// Why files were not pasted on `device`, or cannot be pasted here.
    pub(crate) fn paste_problem(
        problem: PasteProblem,
        session: SessionId,
        device: &str,
        brand: &Brand,
        here: Platform,
    ) -> Self {
        let why = || why_not_pasted(problem, device, brand, here);
        let (name, note) = match problem {
            PasteProblem::TooMany => ("Too many files at once", why()),
            PasteProblem::PathTooLong => ("Folder names are too long", why()),
            PasteProblem::Unreadable => ("Not everything can be read", why()),
            _ => ("Files were not pasted", why()),
        };
        Self {
            id: Self::paste_problem_id(session),
            session_id: session.to_string(),
            name: name.to_owned(),
            note,
            hint: None,
            busy: false,
            percent: 0,
            action: FileAction::Close,
            action_label: label_of(FileAction::Close),
            paths: Vec::new(),
            problem: true,
            over: false,
        }
    }
}

/// "Plans", or "Plans and 2 more"
pub(crate) fn title_of(first: &str, more: usize) -> String {
    match more {
        0 => first.to_owned(),
        more => format!("{first} and {} more", with_thousands(more)),
    }
}

pub(crate) fn label_of(action: FileAction) -> String {
    match action {
        FileAction::Cancel => "Cancel",
        FileAction::Paste => "Paste",
        FileAction::Save => "Save",
        FileAction::Show => "Show",
        FileAction::Close => "Close",
    }
    .to_owned()
}

pub(crate) fn why_not_pasted(
    problem: PasteProblem,
    device: &str,
    brand: &Brand,
    here: Platform,
) -> String {
    // A phone has another switch for the clipboard, and no "Send a file".
    let on_phone = here.is_phone();
    match problem {
        PasteProblem::ClipboardOff if on_phone => {
            "Switch on “Share the clipboard” first.".to_owned()
        }
        PasteProblem::OldVersion if on_phone => {
            format!(
                "{device} has an older {}. Update it there first.",
                brand.name
            )
        }
        PasteProblem::Phone if on_phone => "A phone cannot take pasted files.".to_owned(),
        PasteProblem::NotPossible if on_phone => format!("{device} cannot take pasted files."),
        PasteProblem::NotAllowed => {
            format!("{device} does not allow files. Someone there can change that.")
        }
        PasteProblem::ClipboardNotAllowed => {
            format!("{device} does not share its clipboard. Someone there can change that.")
        }
        PasteProblem::ControlNotAllowed => {
            format!("{device} does not let you control it. Someone there can change that.")
        }
        PasteProblem::ClipboardOff => {
            "“Clipboard” is off in this window. Switch it on and copy them again.".to_owned()
        }
        PasteProblem::OldVersion => format!(
            "{device} has an older {}. Use “Send a file”, or update it there.",
            brand.name
        ),
        PasteProblem::Phone => "A phone cannot take pasted files. Use “Send a file”.".to_owned(),
        PasteProblem::NotPossible => {
            format!("{device} cannot take pasted files. Use “Send a file”.")
        }
        PasteProblem::CopiedBefore => {
            "Copy them again: only files copied during the visit are shared.".to_owned()
        }
        PasteProblem::NothingToCopy => "Links cannot be copied. Copy the files.".to_owned(),
        PasteProblem::TooMany => {
            let most = with_thousands(MAX_COPIED_ENTRIES);
            format!("Copy at most {most}, or put them into one ZIP file.")
        }
        PasteProblem::PathTooLong => {
            "Windows has no room for them. Put the files into one ZIP file.".to_owned()
        }
        PasteProblem::Unreadable => {
            "Something in the folder cannot be opened. Copy only what can.".to_owned()
        }
    }
}

/// "10,000"
pub(crate) fn with_thousands(number: usize) -> String {
    match (number / 1000, number % 1000) {
        (0, rest) => rest.to_string(),
        (thousands, rest) => format!("{},{rest:03}", with_thousands(thousands)),
    }
}

fn percent(done: u64, total: u64) -> u8 {
    let percent = u128::from(done) * 100 / u128::from(total.max(1));
    u8::try_from(percent.min(100)).unwrap_or(100)
}

/// Where the person finds a saved file.
fn place_name(path: &str, brand: &Brand, here: Platform) -> Option<String> {
    if here.is_phone() {
        return Some(phone_place(here, brand));
    }
    let folder = Path::new(path).parent()?.file_name()?;
    Some(folder.to_string_lossy().into_owned())
}

/// The app that shows the files on this phone, and the folder in it.
pub(crate) fn phone_place(here: Platform, brand: &Brand) -> String {
    let app = match here {
        Platform::Ios => "Files",
        _ => "Downloads",
    };
    format!("{app}, folder {}", brand.name)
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
        FileRow::new(update, side, &Brand::default(), Platform::Linux)
    }

    fn update(direction: TransferDirection, state: TransferState) -> TransferUpdate {
        TransferUpdate {
            session_id: SessionId::new(),
            transfer_id: TransferId::new(),
            file_name: "floor-plan.pdf".to_owned(),
            pasted_with: None,
            copied_here: None,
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
        assert_eq!(row.paths, ["/home/ana/Downloads/CrossDesk/floor-plan.pdf"]);
    }

    #[test]
    fn a_phone_names_the_app_that_shows_the_file() {
        let saved = TransferUpdate {
            detail: Some("/var/mobile/Documents/floor-plan.pdf".to_owned()),
            ..update(TransferDirection::Download, TransferState::Completed)
        };
        let note = |here| FileRow::new(&saved, Side::Viewer, &Brand::default(), here).note;
        let (iphone, android) = (note(Platform::Ios), note(Platform::Android));
        assert_eq!(iphone, "48 MB, saved in Files, folder CrossDesk");
        assert_eq!(android, "48 MB, saved in Downloads, folder CrossDesk");
    }

    #[test]
    fn a_phone_must_stay_open_while_its_person_waits_for_files() {
        let hint = |state, side, here| {
            let update = update(TransferDirection::Download, state);
            FileRow::new(&update, side, &Brand::default(), here).hint
        };
        let on_its_way = TransferState::InProgress;
        assert_eq!(
            hint(on_its_way, Side::Viewer, Platform::Android).as_deref(),
            Some("Keep CrossDesk open until this is done.")
        );
        for (state, side, here) in [
            (on_its_way, Side::Viewer, Platform::Windows),
            (on_its_way, Side::Host, Platform::Android),
            (TransferState::Completed, Side::Viewer, Platform::Android),
        ] {
            assert_eq!(hint(state, side, here), None);
        }
    }

    #[test]
    fn a_sent_file_has_nothing_to_show() {
        let sent = update(TransferDirection::Download, TransferState::Completed);
        let row = shown(&sent, Side::Host);
        assert_eq!(row.note, "48 MB, sent");
        assert_eq!(row.action, FileAction::Close);
        assert!(row.paths.is_empty());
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
        assert!(failed.problem && failed.paths.is_empty());
    }

    fn pasted(more: usize, state: TransferState) -> FileRow {
        let paste = TransferUpdate {
            file_name: "Plans".to_owned(),
            pasted_with: Some(more),
            ..update(TransferDirection::Upload, state)
        };
        shown(&paste, Side::Viewer)
    }

    #[test]
    fn a_paste_has_one_line_for_all_files() {
        let row = pasted(2, TransferState::InProgress);
        assert_eq!(row.name, "Plans and 2 more");
        assert_eq!(row.note, "Sending, 31 of 48 MB");
        assert_eq!(row.action, FileAction::Cancel);
        assert_eq!(pasted(0, TransferState::InProgress).name, "Plans");
        let many = pasted(1_250, TransferState::InProgress);
        assert_eq!(many.name, "Plans and 1,250 more");
    }

    #[test]
    fn the_line_of_a_paste_goes_away_when_everything_is_there() {
        assert!(pasted(2, TransferState::Completed).over);
        for state in [TransferState::InProgress, TransferState::Stopped] {
            assert!(!pasted(2, state).over);
        }
        let failed = pasted(2, TransferState::Failed);
        assert!(failed.problem && !failed.over);
        assert_eq!(
            failed.note,
            "Not everything arrived. Copy and paste it again."
        );
        let one_file = update(TransferDirection::Upload, TransferState::Completed);
        assert!(!shown(&one_file, Side::Viewer).over);
    }

    #[test]
    fn a_line_says_why_files_were_not_pasted() {
        let brand = Brand::default();
        let session = SessionId::new();
        let told_on =
            |here, problem| FileRow::paste_problem(problem, session, "Front desk PC", &brand, here);
        let told = |problem| told_on(Platform::Linux, problem);
        let not_allowed = told(PasteProblem::NotAllowed);
        assert_eq!(not_allowed.name, "Files were not pasted");
        assert_eq!(
            not_allowed.note,
            "Front desk PC does not allow files. Someone there can change that."
        );
        assert_eq!(
            told(PasteProblem::ControlNotAllowed).note,
            "Front desk PC does not let you control it. Someone there can change that."
        );
        assert_eq!(
            told(PasteProblem::OldVersion).note,
            "Front desk PC has an older CrossDesk. Use “Send a file”, or update it there."
        );
        let too_many = told(PasteProblem::TooMany);
        assert_eq!(too_many.name, "Too many files at once");
        assert_eq!(
            too_many.note,
            "Copy at most 10,000, or put them into one ZIP file."
        );
        assert!(too_many.problem);
        assert_eq!(
            told(PasteProblem::PathTooLong).name,
            "Folder names are too long"
        );
        assert_eq!(
            told_on(Platform::Ios, PasteProblem::OldVersion).note,
            "Front desk PC has an older CrossDesk. Update it there first."
        );
        assert_eq!(
            told_on(Platform::Android, PasteProblem::ClipboardOff).note,
            "Switch on “Share the clipboard” first."
        );
        // Trying again does not make a second line.
        assert_eq!(too_many.id, not_allowed.id);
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
