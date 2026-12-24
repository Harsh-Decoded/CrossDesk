//! The lines on a phone about files that are copied and pasted. Their buttons do there what Ctrl+C
//! and Ctrl+V do on a computer.

use cdrp_application::ports::PasteProblem;
use cdrp_domain::copied_files::{CopiedList, EntryKind};
use cdrp_domain::{Platform, SessionId};

use crate::brand::Brand;
use crate::transfers::{
    FileAction, FileRow, label_of, phone_place, size_text, title_of, why_not_pasted, with_thousands,
};

/// The files of one line.
#[derive(Debug, Clone, Copy)]
pub struct PhoneFiles<'a> {
    /// The same from the first news to the last.
    pub id: &'a str,
    pub session: SessionId,
    /// The computer on the other side.
    pub device: &'a str,
    pub list: &'a CopiedList,
}

/// While files are on their way, their line is like the one of every other file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhoneFilesState {
    /// The person chose them on this phone, and can paste them on the computer now.
    Chosen,
    /// Somebody copied them on the computer, and the person can save them on this phone now.
    Copied,
    /// They are on this phone now.
    Saved { paths: Vec<String> },
    NotThere {
        why: WhyNotThere,
        /// What the button does, if another try can help.
        again: Option<FileAction>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhyNotThere {
    /// Most likely somebody left the app.
    Interrupted,
    /// Somebody at the computer stopped it.
    StoppedThere,
    /// The computer does not give them now. Behind its lock screen nobody would see it.
    NotNow,
    /// Whoever pasted chosen files on the computer did not want all of them.
    NotTaken,
    /// It is not possible any more.
    NotPossible(PasteProblem),
    /// A chosen file is gone from this phone, or cannot be loaded.
    UnreadableHere(String),
    /// A copied file cannot be read on the computer.
    UnreadableThere(String),
    /// A copied file was changed on the computer.
    Changed,
    NoRoom {
        needed: u64,
        free: u64,
    },
    CannotWrite,
}

impl FileRow {
    pub(crate) fn on_phone(
        files: PhoneFiles<'_>,
        state: PhoneFilesState,
        brand: &Brand,
        here: Platform,
    ) -> Self {
        let device = files.device;
        let size = size_text(files.list.size());
        let mut paths = Vec::new();
        let (name, note, action) = match state {
            PhoneFilesState::Chosen => {
                let are = if is_one(files.list) { "is" } else { "are" };
                (
                    format!("{} {are} ready", count_text(files.list)),
                    format!("Open a folder on {device}, then tap Paste."),
                    FileAction::Paste,
                )
            }
            PhoneFilesState::Copied => (
                format!("{} copied", count_text(files.list)),
                format!("On {device}, {size}"),
                FileAction::Save,
            ),
            PhoneFilesState::Saved { paths: places } => {
                paths = places;
                let (first, more) = files.list.title();
                (
                    title_of(&first, more),
                    format!("{size}, saved in {}", phone_place(here, brand)),
                    FileAction::Show,
                )
            }
            PhoneFilesState::NotThere { why, again } => {
                return Self {
                    problem: true,
                    ..Self::waiting(
                        files,
                        not_there_name(&why, files.list),
                        why_not_there(why, again, files, brand, here),
                        again.unwrap_or(FileAction::Close),
                    )
                };
            }
        };
        Self {
            paths,
            ..Self::waiting(files, name, note, action)
        }
    }

    /// Nothing moves: it is the turn of the person.
    fn waiting(files: PhoneFiles<'_>, name: String, note: String, action: FileAction) -> Self {
        Self {
            id: files.id.to_owned(),
            session_id: files.session.to_string(),
            name,
            note,
            hint: None,
            busy: false,
            percent: 0,
            action,
            action_label: label_of(action),
            paths: Vec::new(),
            problem: false,
            over: false,
        }
    }
}

fn not_there_name(why: &WhyNotThere, list: &CopiedList) -> String {
    match (why, is_one(list)) {
        (WhyNotThere::NoRoom { .. }, true) => "The file was not saved",
        (WhyNotThere::NoRoom { .. }, false) => "Files were not saved",
        (_, true) => "The file did not arrive",
        (_, false) => "Not all files arrived",
    }
    .to_owned()
}

fn why_not_there(
    why: WhyNotThere,
    again: Option<FileAction>,
    files: PhoneFiles<'_>,
    brand: &Brand,
    here: Platform,
) -> String {
    let device = files.device;
    let is_one = is_one(files.list);
    let (they_are, them, the_files) = if is_one {
        ("it is", "it", "file")
    } else {
        ("they are", "them", "files")
    };
    let can_try_again = again.is_some();
    match why {
        WhyNotThere::Interrupted => format!("Keep {} open until {they_are} there.", brand.name),
        WhyNotThere::StoppedThere => format!("It was stopped on {device}."),
        WhyNotThere::NotPossible(problem) => why_not_pasted(problem, device, brand, here),
        WhyNotThere::UnreadableHere(name) => {
            format!("{name} cannot be read. Choose the {the_files} again.")
        }
        WhyNotThere::UnreadableThere(name) => {
            format!("{name} cannot be read. Copy the {the_files} again.")
        }
        WhyNotThere::NotTaken => format!("{device} did not take all of {them}."),
        WhyNotThere::NotNow if can_try_again => {
            format!("{device} does not give {them} now. Unlock it, then tap Save again.")
        }
        WhyNotThere::NotNow => {
            format!("{device} does not give {them} now. Copy the {the_files} again.")
        }
        WhyNotThere::Changed if can_try_again => {
            format!("A file was changed on {device}. Tap Save again.")
        }
        WhyNotThere::Changed => {
            format!("A file was changed on {device}. Copy the {the_files} again.")
        }
        WhyNotThere::NoRoom { needed, free } => format!(
            "{} {}. Only {} are free here. Make room first.",
            if is_one { "It needs" } else { "They need" },
            size_text(needed),
            size_text(free)
        ),
        WhyNotThere::CannotWrite if can_try_again => {
            "This phone cannot save more. Make room, then tap Save again.".to_owned()
        }
        WhyNotThere::CannotWrite => {
            format!("This phone cannot save more. Make room, then copy the {the_files} again.")
        }
    }
}

/// "3 files", or "2 folders" if there are no files in them.
fn count_text(list: &CopiedList) -> String {
    let (count, what) = match files_in(list) {
        0 => (list.entries().len(), "folder"),
        files => (files, "file"),
    };
    let s = if count == 1 { "" } else { "s" };
    format!("{} {what}{s}", with_thousands(count))
}

fn is_one(list: &CopiedList) -> bool {
    list.entries().len() == 1
}

fn files_in(list: &CopiedList) -> usize {
    let is_file = |kind: EntryKind| matches!(kind, EntryKind::File { .. });
    let entries = list.entries().iter();
    entries.filter(|entry| is_file(entry.kind)).count()
}

#[cfg(test)]
mod tests {
    use cdrp_domain::copied_files::CopiedEntry;

    use super::*;

    fn list(entries: &[(&str, Option<u64>)]) -> CopiedList {
        let entry = |(name, size): &(&str, Option<u64>)| CopiedEntry {
            name: (*name).to_owned(),
            folder: None,
            kind: size.map_or(EntryKind::Folder, |size| EntryKind::File { size }),
            modified: None,
        };
        CopiedList::new(entries.iter().map(entry).collect()).unwrap()
    }

    fn three() -> CopiedList {
        list(&[
            ("contract.pdf", Some(8_000_000)),
            ("floor-plan.pdf", Some(20_000_000)),
            ("price-list.xlsx", Some(20_000_000)),
        ])
    }

    fn on(here: Platform, list: &CopiedList, state: PhoneFilesState) -> FileRow {
        let files = PhoneFiles {
            id: "copied-1",
            session: SessionId::new(),
            device: "Front desk PC",
            list,
        };
        FileRow::on_phone(files, state, &Brand::default(), here)
    }

    fn told(list: &CopiedList, state: PhoneFilesState) -> (String, String, FileAction) {
        let row = on(Platform::Android, list, state);
        assert!(!row.busy && !row.over && row.id == "copied-1");
        (row.name, row.note, row.action)
    }

    fn not_there(list: &CopiedList, why: WhyNotThere) -> (String, String, FileAction) {
        told(list, PhoneFilesState::NotThere { why, again: None })
    }

    #[test]
    fn chosen_files_can_be_pasted() {
        let (name, note, action) = told(&three(), PhoneFilesState::Chosen);
        assert_eq!(name, "3 files are ready");
        assert_eq!(note, "Open a folder on Front desk PC, then tap Paste.");
        assert_eq!(action, FileAction::Paste);
        let one = list(&[("site.jpg", Some(5))]);
        assert_eq!(told(&one, PhoneFilesState::Chosen).0, "1 file is ready");
    }

    #[test]
    fn copied_files_can_be_saved() {
        let (name, note, action) = told(&three(), PhoneFilesState::Copied);
        assert_eq!(name, "3 files copied");
        assert_eq!(note, "On Front desk PC, 48 MB");
        assert_eq!(action, FileAction::Save);
        let copied = |entries: &[_]| told(&list(entries), PhoneFilesState::Copied).0;
        assert_eq!(copied(&[("a", None), ("b", Some(1))]), "1 file copied");
        assert_eq!(copied(&[("a", None), ("b", None)]), "2 folders copied");
    }

    #[test]
    fn the_line_says_where_saved_files_are() {
        let saved = || PhoneFilesState::Saved {
            paths: vec!["Download/CrossDesk/contract.pdf".to_owned()],
        };
        let android = on(Platform::Android, &three(), saved());
        assert_eq!(android.name, "contract.pdf and 2 more");
        assert_eq!(android.note, "48 MB, saved in Downloads, folder CrossDesk");
        assert_eq!(android.action_label, "Show");
        assert_eq!(android.paths, ["Download/CrossDesk/contract.pdf"]);
        let iphone = on(Platform::Ios, &three(), saved());
        assert_eq!(iphone.note, "48 MB, saved in Files, folder CrossDesk");
    }

    #[test]
    fn the_line_says_why_files_are_not_there() {
        let (name, note, action) = not_there(&three(), WhyNotThere::Interrupted);
        assert_eq!(name, "Not all files arrived");
        assert_eq!(note, "Keep CrossDesk open until they are there.");
        assert_eq!(action, FileAction::Close);

        let film = WhyNotThere::UnreadableHere("site-walk.mp4".to_owned());
        assert_eq!(
            not_there(&three(), film).1,
            "site-walk.mp4 cannot be read. Choose the files again."
        );
        let not_allowed = WhyNotThere::NotPossible(PasteProblem::NotAllowed);
        assert_eq!(
            not_there(&three(), not_allowed).1,
            "Front desk PC does not allow files. Someone there can change that."
        );
        let full = WhyNotThere::NoRoom {
            needed: 1_400_000_000,
            free: 620_000_000,
        };
        let (name, note, _) = not_there(&three(), full);
        assert_eq!(name, "Files were not saved");
        assert_eq!(
            note,
            "They need 1.4 GB. Only 620 MB are free here. Make room first."
        );
    }

    #[test]
    fn one_file_is_not_many() {
        let one = list(&[("site.jpg", Some(5))]);
        let (name, note, _) = not_there(&one, WhyNotThere::Interrupted);
        assert_eq!(name, "The file did not arrive");
        assert_eq!(note, "Keep CrossDesk open until it is there.");
        let (_, note, _) = not_there(&one, WhyNotThere::NotTaken);
        assert_eq!(note, "Front desk PC did not take all of it.");
    }

    #[test]
    fn another_try_has_a_button() {
        let state = PhoneFilesState::NotThere {
            why: WhyNotThere::Interrupted,
            again: Some(FileAction::Paste),
        };
        let row = on(Platform::Android, &three(), state);
        assert_eq!((row.action_label.as_str(), row.problem), ("Paste", true));
    }

    #[test]
    fn a_line_names_the_button_only_if_it_has_one() {
        let note = |why, again| told(&three(), PhoneFilesState::NotThere { why, again }).1;
        for (why, with_button, without) in [
            (
                WhyNotThere::Changed,
                "A file was changed on Front desk PC. Tap Save again.",
                "A file was changed on Front desk PC. Copy the files again.",
            ),
            (
                WhyNotThere::NotNow,
                "Front desk PC does not give them now. Unlock it, then tap Save again.",
                "Front desk PC does not give them now. Copy the files again.",
            ),
            (
                WhyNotThere::CannotWrite,
                "This phone cannot save more. Make room, then tap Save again.",
                "This phone cannot save more. Make room, then copy the files again.",
            ),
        ] {
            assert_eq!(note(why.clone(), Some(FileAction::Save)), with_button);
            assert_eq!(note(why, None), without);
        }
    }
}
