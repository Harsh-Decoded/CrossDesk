//! One copy of files, as the person sees it on the phone.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use cdrp_application::CancellationToken;
use cdrp_application::copied_files::Saved;
use cdrp_application::ports::{CopiedFiles, TransferState, TransferUpdate};
use cdrp_domain::copied_files::CopiedList;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{SessionId, TransferId};
use cdrp_presentation::{
    FileAction, FileRow, PhoneFiles, PhoneFilesState, Presenter, Side, WhyNotThere,
};

use super::chosen::ChosenFiles;

/// What the person sees.
pub(super) struct Screen {
    pub presenter: Arc<Presenter>,
    /// The session that the lines belong to, and the computer on the other side.
    pub session: Option<(SessionId, String)>,
    /// Not shown yet, the oldest first.
    pub news: Vec<FileRow>,
}

/// One copy, from the moment it can be pasted or saved until the person needs it no more.
pub(super) struct Line {
    pub id: String,
    /// The number of the copy. It gets another one when the computer offers the same files again.
    pub number: u64,
    pub files: Files,
    /// They can be pasted, or saved, now.
    pub is_offered: bool,
    pub phase: Phase,
    /// What the core below calls it while it is on its way.
    pub transfer: Option<TransferId>,
    /// The person tapped "Cancel".
    pub is_cancelled: bool,
    /// When the person tapped "Paste", until the computer reads something.
    pub tapped: Option<Instant>,
    /// What the screen shows.
    row: Option<FileRow>,
}

pub(super) enum Files {
    /// On this phone, to paste them on the computer.
    Chosen(Arc<ChosenFiles>),
    /// On the computer, to save them on this phone.
    Copied(Copied),
}

pub(super) struct Copied {
    pub files: Arc<dyn CopiedFiles>,
    /// The same names, copied once more while `files` are being saved.
    newer: Option<Arc<dyn CopiedFiles>>,
    /// Empty while files are being saved: whoever does that has it.
    saved: Saved,
    /// How much is saved, also while files are being saved.
    bytes: Arc<AtomicU64>,
    pub stop: CancellationToken,
}

#[derive(PartialEq, Eq)]
pub(super) enum Phase {
    /// For a tap on "Paste" or "Save".
    Waiting,
    Moving,
    /// "Save" was tapped, but after a "Cancel" nothing can be read before the computer offers the
    /// files again. That takes a moment.
    WaitingForComputer,
    NotThere(WhyNotThere),
}

/// Files that are to be saved now.
pub(super) struct SaveJob {
    pub line: String,
    pub files: Arc<dyn CopiedFiles>,
    pub saved: Saved,
    pub stop: CancellationToken,
}

impl Copied {
    pub fn new(files: Arc<dyn CopiedFiles>) -> Self {
        let saved = Saved::default();
        Self {
            files,
            newer: None,
            bytes: saved.bytes(),
            saved,
            stop: CancellationToken::new(),
        }
    }

    /// The computer offers the same files again.
    fn go_on_with(&mut self, files: Arc<dyn CopiedFiles>) {
        self.saved.go_on_with(self.files.list(), files.list());
        self.files = files;
    }
}

impl Line {
    pub fn new(number: u64, files: Files, screen: &Screen) -> Self {
        let session = screen.session.as_ref().map(|(id, _)| id.to_string());
        Self {
            id: format!("{}-{number}", session.unwrap_or_default()),
            number,
            files,
            is_offered: true,
            phase: Phase::Waiting,
            transfer: None,
            is_cancelled: false,
            tapped: None,
            row: None,
        }
    }

    pub const fn direction(&self) -> TransferDirection {
        match self.files {
            Files::Chosen(_) => TransferDirection::Upload,
            Files::Copied(_) => TransferDirection::Download,
        }
    }

    fn list(&self) -> &CopiedList {
        match &self.files {
            Files::Chosen(files) => files.list(),
            Files::Copied(copied) => copied.files.list(),
        }
    }

    pub fn is_same_copy(&self, list: &CopiedList) -> bool {
        self.direction() == TransferDirection::Download && self.list().is_same_copy(list)
    }

    pub fn is_on_its_way(&self) -> bool {
        matches!(self.phase, Phase::Moving | Phase::WaitingForComputer)
    }

    pub fn is_being_saved(&self) -> bool {
        self.direction() == TransferDirection::Download && self.phase == Phase::Moving
    }

    /// By something on the computer, as far as this phone knows.
    pub fn is_stopped(&self) -> bool {
        matches!(
            self.phase,
            Phase::NotThere(WhyNotThere::StoppedThere | WhyNotThere::NotNow)
        )
    }

    /// Leaving the app ends the session, and these files with it.
    pub fn is_unfinished(&self) -> bool {
        let was_on_its_way = matches!(
            self.phase,
            Phase::NotThere(WhyNotThere::Interrupted | WhyNotThere::StoppedThere)
        );
        was_on_its_way || self.is_on_its_way()
    }

    pub fn has_button(&self) -> bool {
        let row = self.row.as_ref();
        row.is_some_and(|row| row.action != FileAction::Close)
    }

    pub fn bytes_left(&self) -> u64 {
        match &self.files {
            Files::Chosen(_) => 0,
            Files::Copied(copied) => copied.saved.bytes_left(copied.files.list()),
        }
    }

    // ------------------------------------------------------------ files of this phone

    /// Also when the computer read them in several pastes: a file manager can make a long pause to
    /// ask the person there something.
    pub fn is_all_sent(&self) -> bool {
        matches!(&self.files, Files::Chosen(files) if files.is_all_sent())
    }

    pub fn why_not_read(&self) -> WhyNotThere {
        let unreadable = match &self.files {
            Files::Chosen(files) => files.unreadable(),
            Files::Copied(_) => None,
        };
        unreadable.map_or(WhyNotThere::Interrupted, WhyNotThere::UnreadableHere)
    }

    // ------------------------------------------------------------ files of the computer

    pub fn start_saving(&mut self, screen: &mut Screen) -> Option<SaveJob> {
        let Files::Copied(copied) = &mut self.files else {
            return None;
        };
        let is_over = copied.files.is_over();
        let job = (!is_over).then(|| {
            copied.stop = CancellationToken::new();
            copied.bytes = copied.saved.bytes();
            SaveJob {
                line: self.id.clone(),
                files: Arc::clone(&copied.files),
                saved: std::mem::take(&mut copied.saved),
                stop: copied.stop.clone(),
            }
        });
        self.transfer = None;
        self.is_cancelled = false;
        self.phase = if is_over {
            Phase::WaitingForComputer
        } else {
            Phase::Moving
        };
        self.show_as_moving(screen, 0);
        job
    }

    /// The computer offers the same files once more, under another number.
    pub fn offered_again(
        &mut self,
        number: u64,
        files: Arc<dyn CopiedFiles>,
        screen: &mut Screen,
    ) -> Option<SaveJob> {
        self.number = number;
        self.is_offered = true;
        if let Files::Copied(copied) = &mut self.files {
            if self.phase == Phase::Moving {
                copied.newer = Some(files);
                return None;
            }
            copied.go_on_with(files);
        }
        match self.phase {
            Phase::WaitingForComputer => return self.start_saving(screen),
            // It says what went wrong, and has a button for another try.
            Phase::NotThere(_) if self.has_button() => {}
            _ => self.wait(screen),
        }
        None
    }

    /// Not everything was saved. Another try goes on from here.
    pub fn keep(&mut self, saved: Saved) {
        if let Files::Copied(copied) = &mut self.files {
            copied.saved = saved;
            if let Some(newer) = copied.newer.take() {
                copied.go_on_with(newer);
            }
        }
    }

    /// Everything was saved. The line stays until the person closes it, and nothing can happen to
    /// it any more. Returns what was copied meanwhile, if it is not the same.
    pub fn show_saved(mut self, saved: Saved, screen: &mut Screen) -> Option<Self> {
        let paths = saved.paths();
        self.show(screen, PhoneFilesState::Saved { paths });
        self.keep(saved);
        let Files::Copied(copied) = self.files else {
            return None;
        };
        let has_all = copied.saved.has_all_of(copied.files.list());
        let files = Files::Copied(Copied::new(copied.files));
        (self.is_offered && !has_all).then(|| Self::new(self.number, files, screen))
    }

    // ------------------------------------------------------------ on the screen

    pub fn wait(&mut self, screen: &mut Screen) {
        self.phase = Phase::Waiting;
        self.tapped = None;
        let state = match self.files {
            Files::Chosen(_) => PhoneFilesState::Chosen,
            Files::Copied(_) => PhoneFilesState::Copied,
        };
        self.show(screen, state);
    }

    /// `bytes_sent`: only for files of this phone.
    pub fn show_as_moving(&mut self, screen: &mut Screen, bytes_sent: u64) {
        let bytes_done = match &self.files {
            Files::Chosen(_) => bytes_sent,
            Files::Copied(copied) => copied.bytes.load(Ordering::Relaxed),
        };
        let bytes_total = self.list().size();
        let (file_name, more) = self.list().title();
        let Some((session_id, _)) = &screen.session else {
            return;
        };
        let row = screen.presenter.file(
            &TransferUpdate {
                session_id: *session_id,
                transfer_id: self.transfer.unwrap_or_default(),
                file_name,
                pasted_with: Some(more),
                copied_here: None,
                direction: self.direction(),
                bytes_done: bytes_total.min(bytes_done),
                bytes_total,
                state: TransferState::InProgress,
                detail: None,
            },
            Side::Viewer,
        );
        self.show_row(screen, row);
    }

    pub fn fail(&mut self, screen: &mut Screen, why: WhyNotThere) {
        // Otherwise the person has to choose or copy them once more.
        self.is_offered &= matches!(
            why,
            WhyNotThere::Interrupted
                | WhyNotThere::StoppedThere
                | WhyNotThere::NotNow
                | WhyNotThere::NotTaken
                | WhyNotThere::Changed
                | WhyNotThere::CannotWrite
        );
        self.phase = Phase::NotThere(why);
        self.tapped = None;
        self.show_why(screen);
    }

    /// Another try is not possible any more.
    pub fn lose_button(&mut self, screen: &mut Screen) {
        if self.has_button() {
            self.show_why(screen);
        }
    }

    fn show_why(&mut self, screen: &mut Screen) {
        let Phase::NotThere(why) = &self.phase else {
            return;
        };
        let button = match self.files {
            Files::Chosen(_) => FileAction::Paste,
            Files::Copied(_) => FileAction::Save,
        };
        let why = why.clone();
        let again = self.is_offered.then_some(button);
        self.show(screen, PhoneFilesState::NotThere { why, again });
    }

    /// Nobody needs the line any more.
    pub fn leave(mut self, screen: &mut Screen) {
        if let Some(row) = self.row.take() {
            self.show_row(screen, FileRow { over: true, ..row });
        }
    }

    /// The same, and `last` is the news that everything was pasted.
    pub fn leave_with(mut self, screen: &mut Screen, last: &TransferUpdate) {
        self.row = Some(screen.presenter.file(last, Side::Viewer));
        self.leave(screen);
    }

    fn show(&mut self, screen: &mut Screen, state: PhoneFilesState) {
        let Some((session, device)) = &screen.session else {
            return;
        };
        let files = PhoneFiles {
            id: &self.id,
            session: *session,
            device,
            list: self.list(),
        };
        let row = screen.presenter.phone_files(files, state);
        self.show_row(screen, row);
    }

    fn show_row(&mut self, screen: &mut Screen, row: FileRow) {
        let id = self.id.clone();
        let row = FileRow { id, ..row };
        self.row = Some(row.clone());
        screen.news.push(row);
    }
}
