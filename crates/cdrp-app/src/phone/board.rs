//! The files of one session, as lines on the screen of the phone: which of them wait, are on their
//! way, or did not arrive.
//!
//! Nothing here waits, reads or writes. [`super::clipboard`] does that.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cdrp_application::copied_files::{SaveError, Saved};
use cdrp_application::ports::{CopiedFiles, PasteProblem, TransferState, TransferUpdate};
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{PermissionSet, SessionId, TransferId};
use cdrp_presentation::{FileRow, Presenter, WhyNotThere};

use super::chosen::ChosenFiles;
use super::line::{Copied, Files, Line, Phase, SaveJob, Screen};

/// Two taps on "Paste" within this time are meant as one. Before the computer reads the first file,
/// nothing on the screen tells that the first one worked.
const DOUBLE_TAP: Duration = Duration::from_secs(2);

pub(super) struct Board {
    screen: Screen,
    lines: Vec<Line>,
    /// Counts everything that is copied, on both sides.
    last_number: u64,
    permissions: PermissionSet,
    /// "Share the clipboard"
    is_switched_on: bool,
    /// The session has ended, so nothing gets a line any more.
    is_over: bool,
}

impl Board {
    pub fn new(presenter: Arc<Presenter>) -> Self {
        Self {
            screen: Screen {
                presenter,
                session: None,
                news: Vec::new(),
            },
            lines: Vec::new(),
            last_number: 0,
            permissions: PermissionSet::empty(),
            is_switched_on: true,
            is_over: false,
        }
    }

    pub fn start(&mut self, session: SessionId, device: String, permissions: PermissionSet) {
        self.permissions = permissions;
        self.screen.session = Some((session, device));
    }

    /// Lets go of all files. Returns whether something was on its way and is not there.
    pub fn end(&mut self) -> bool {
        let lines = std::mem::take(&mut self.lines);
        for line in &lines {
            if let Files::Copied(copied) = &line.files {
                copied.stop.cancel();
            }
        }
        self.is_over = true;
        self.screen.session = None;
        self.screen.news.clear();
        lines.iter().any(Line::is_unfinished)
    }

    pub fn session(&self) -> Option<(SessionId, &str)> {
        let (id, device) = self.screen.session.as_ref()?;
        Some((*id, device))
    }

    /// What the screen has to show now, the oldest first.
    pub fn take_news(&mut self) -> Vec<FileRow> {
        std::mem::take(&mut self.screen.news)
    }

    // ------------------------------------------------------------ from this phone

    pub fn choose(&mut self, files: ChosenFiles) {
        self.replace(TransferDirection::Upload);
        let number = self.next_number();
        self.add(number, Files::Chosen(Arc::new(files)));
    }

    /// The number of the chosen files that can be pasted now.
    pub fn chosen_now(&self) -> Option<u64> {
        let mut offered = self.lines.iter().filter(|line| line.is_offered);
        let chosen = offered.find(|line| line.direction() == TransferDirection::Upload);
        chosen.map(|line| line.number)
    }

    pub fn chosen(&self, number: u64) -> Option<Arc<ChosenFiles>> {
        let line = self.lines.iter().find(|line| line.number == number)?;
        match &line.files {
            Files::Chosen(files) => Some(Arc::clone(files)),
            Files::Copied(_) => None,
        }
    }

    /// The person tapped "Paste". Returns whether to press the keys.
    pub fn paste(&mut self, now: Instant) -> bool {
        let chosen = self.chosen_now();
        let mut lines = self.lines.iter_mut();
        let Some(line) = lines.find(|line| Some(line.number) == chosen) else {
            return false;
        };
        let tapped = line.tapped.filter(|before| now < *before + DOUBLE_TAP);
        if tapped.is_some() || line.phase == Phase::Moving {
            return false;
        }
        line.tapped = Some(now);
        true
    }

    /// Text or files were copied on the computer. Whoever pastes there now means those.
    pub fn forget_chosen(&mut self) {
        self.replace(TransferDirection::Upload);
    }

    // ------------------------------------------------------------ from the computer

    /// Files were copied on the computer. The same ones come again after "Cancel", and when one of
    /// them has changed. Returns their number, and what to save at once.
    pub fn offer(&mut self, files: Arc<dyn CopiedFiles>) -> (u64, Option<SaveJob>) {
        self.forget_chosen();
        let number = self.next_number();
        let Some(mut line) = self.take(|line| line.is_same_copy(files.list())) else {
            self.replace(TransferDirection::Download);
            self.add(number, Files::Copied(Copied::new(files)));
            return (number, None);
        };
        let job = line.offered_again(number, files, &mut self.screen);
        self.lines.push(line);
        (number, job)
    }

    pub fn is_offered(&self, number: u64) -> bool {
        let mut lines = self.lines.iter();
        lines.any(|line| line.number == number && line.is_offered)
    }

    /// The files cannot be saved any more, unless they come again in a moment. Returns whether
    /// somebody has to look after that moment: see [`Self::take_away`].
    pub fn withdraw(&mut self, number: u64) -> bool {
        let mut lines = self.lines.iter_mut();
        let line = lines.find(|line| line.number == number && line.is_offered);
        line.map(|line| line.is_offered = false).is_some()
    }

    /// They did not come again.
    pub fn take_away(&mut self, number: u64) {
        let Some(mut line) = self.take(|line| line.number == number && !line.is_offered) else {
            return;
        };
        match line.phase {
            Phase::Waiting => return line.leave(&mut self.screen),
            Phase::WaitingForComputer => line.fail(&mut self.screen, WhyNotThere::StoppedThere),
            Phase::NotThere(_) => line.lose_button(&mut self.screen),
            Phase::Moving => {}
        }
        self.lines.push(line);
    }

    /// The person tapped "Save". `free_bytes`: the room on this phone, if known.
    pub fn save(&mut self, free_bytes: Option<u64>) -> Option<SaveJob> {
        let line = self.lines.iter_mut().find(|line| {
            line.is_offered
                && line.direction() == TransferDirection::Download
                && !line.is_on_its_way()
        })?;
        let needed = line.bytes_left();
        match free_bytes {
            Some(free) if free < needed => {
                line.fail(&mut self.screen, WhyNotThere::NoRoom { needed, free });
                None
            }
            _ => line.start_saving(&mut self.screen),
        }
    }

    /// `files` are those that were saved. The computer can have offered newer ones meanwhile.
    pub fn saving_ended(
        &mut self,
        id: &str,
        files: &dyn CopiedFiles,
        saved: Saved,
        result: Result<(), SaveError>,
    ) {
        let Some(mut line) = self.take(|line| line.id == id) else {
            return;
        };
        let Err(error) = result else {
            if let Some(newer) = line.show_saved(saved, &mut self.screen) {
                self.show_new(newer);
            }
            return;
        };
        line.keep(saved);
        let why = match error {
            SaveError::Stopped if files.is_over() => {
                return self.stopped(line, WhyNotThere::StoppedThere);
            }
            SaveError::Stopped => return self.stopped(line, WhyNotThere::NotNow),
            SaveError::Silent => WhyNotThere::Interrupted,
            SaveError::Changed => WhyNotThere::Changed,
            SaveError::CannotWrite => WhyNotThere::CannotWrite,
            SaveError::Unreadable(place) => {
                let entry = files.list().entries().get(place);
                let name = entry.map(|entry| entry.name.clone());
                WhyNotThere::UnreadableThere(name.unwrap_or_default())
            }
        };
        line.fail(&mut self.screen, why);
        self.lines.push(line);
    }

    // ------------------------------------------------------------ both ways

    /// News of files on their way. `false`: they have no line here.
    pub fn update(&mut self, update: &TransferUpdate) -> bool {
        match update.direction {
            TransferDirection::Upload => self.show_pasting(update),
            TransferDirection::Download => {
                self.show_saving(update);
                // Nobody else than `save` reads files of the computer. If they have no line now,
                // this is late news of one that has ended.
                true
            }
        }
    }

    fn show_pasting(&mut self, update: &TransferUpdate) -> bool {
        let Some(mut line) = self.take(|line| Some(line.number) == update.copied_here) else {
            return false;
        };
        line.transfer = Some(update.transfer_id);
        let has_all = update.bytes_done >= update.bytes_total;
        let why = match update.state {
            TransferState::InProgress => {
                line.phase = Phase::Moving;
                line.show_as_moving(&mut self.screen, update.bytes_done);
                self.lines.push(line);
                return true;
            }
            TransferState::Completed if has_all || line.is_all_sent() => {
                line.leave_with(&mut self.screen, update);
                return true;
            }
            TransferState::Stopped => {
                self.stopped(line, WhyNotThere::StoppedThere);
                return true;
            }
            TransferState::Completed => WhyNotThere::NotTaken,
            TransferState::Failed => line.why_not_read(),
        };
        line.fail(&mut self.screen, why);
        self.lines.push(line);
        true
    }

    /// Only how far it is: how it ends is told to [`Self::saving_ended`].
    fn show_saving(&mut self, update: &TransferUpdate) {
        let id = Some(update.transfer_id);
        let place_of = |transfer: Option<TransferId>| {
            let mut lines = self.lines.iter();
            lines.position(|line| line.is_being_saved() && line.transfer == transfer)
        };
        let place = place_of(id).or_else(|| place_of(None));
        let Some(line) = place.and_then(|place| self.lines.get_mut(place)) else {
            return;
        };
        if update.state == TransferState::InProgress {
            line.transfer = id;
            line.show_as_moving(&mut self.screen, 0);
        } else {
            // The next file can begin another one.
            line.transfer = None;
        }
    }

    /// `why`, if the person did not do it.
    fn stopped(&mut self, mut line: Line, why: WhyNotThere) {
        let is_cancelled = std::mem::take(&mut line.is_cancelled);
        let screen = &mut self.screen;
        if let Some(problem) = PasteProblem::of_session(self.permissions, self.is_switched_on) {
            line.fail(screen, WhyNotThere::NotPossible(problem));
        } else if !is_cancelled {
            line.fail(screen, why);
        } else if line.is_offered {
            line.wait(screen);
        } else {
            return line.leave(screen);
        }
        self.lines.push(line);
    }

    /// The person tapped "Cancel". `None`: no line has this name. Otherwise the transfer that has
    /// to be stopped, if there is one.
    pub fn stop(&mut self, id: &str) -> Option<Option<TransferId>> {
        let line = self.lines.iter_mut().find(|line| line.id == id)?;
        match line.phase {
            Phase::Moving => {
                line.is_cancelled = true;
                if let Files::Copied(copied) = &line.files {
                    copied.stop.cancel();
                }
                return Some(line.transfer);
            }
            Phase::WaitingForComputer => line.wait(&mut self.screen),
            Phase::Waiting | Phase::NotThere(_) => {}
        }
        Some(None)
    }

    /// The person closed the line. Files that were not pasted yet are taken back. `false`: no line
    /// has this name.
    pub fn close(&mut self, id: &str) -> bool {
        let Some(line) = self.take(|line| line.id == id) else {
            return false;
        };
        if line.is_on_its_way() {
            // Only "Cancel" stops it.
            self.lines.push(line);
        } else {
            line.leave(&mut self.screen);
        }
        true
    }

    /// The person at the computer allows more, or less. Returns whether files can be pasted again.
    pub fn allow(&mut self, permissions: PermissionSet) -> bool {
        self.change(|board| board.permissions = permissions)
    }

    /// The same for the switch "Share the clipboard".
    pub fn switch(&mut self, is_on: bool) -> bool {
        self.change(|board| board.is_switched_on = is_on)
    }

    fn change(&mut self, change: impl FnOnce(&mut Self)) -> bool {
        let problem =
            |board: &Self| PasteProblem::of_session(board.permissions, board.is_switched_on);
        let before = problem(self);
        change(self);
        let now = problem(self);
        if let Some(problem) = now {
            self.take_back(problem);
        }
        before.is_some() && now.is_none()
    }

    fn take_back(&mut self, problem: PasteProblem) {
        for mut line in std::mem::take(&mut self.lines) {
            line.is_offered = false;
            match line.phase {
                Phase::Waiting => {
                    line.leave(&mut self.screen);
                    continue;
                }
                Phase::WaitingForComputer => {
                    line.fail(&mut self.screen, WhyNotThere::NotPossible(problem));
                }
                Phase::NotThere(_) if line.has_button() || line.is_stopped() => {
                    line.fail(&mut self.screen, WhyNotThere::NotPossible(problem));
                }
                // What is on its way is stopped from below, and then comes to `stopped`. That can
                // also happen before the news of the problem comes here.
                Phase::NotThere(_) | Phase::Moving => {}
            }
            self.lines.push(line);
        }
    }

    /// Something newer was copied. What is on its way goes on.
    fn replace(&mut self, direction: TransferDirection) {
        for mut line in std::mem::take(&mut self.lines) {
            if line.direction() == direction {
                line.is_offered = false;
                if line.phase != Phase::Moving {
                    line.leave(&mut self.screen);
                    continue;
                }
            }
            self.lines.push(line);
        }
    }

    fn add(&mut self, number: u64, files: Files) {
        if !self.is_over {
            self.show_new(Line::new(number, files, &self.screen));
        }
    }

    fn show_new(&mut self, mut line: Line) {
        line.wait(&mut self.screen);
        self.lines.push(line);
    }

    fn next_number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }

    /// Takes a line out. Whoever does that puts it back, unless the person needs it no more.
    fn take(&mut self, is_it: impl FnMut(&Line) -> bool) -> Option<Line> {
        let place = self.lines.iter().position(is_it)?;
        Some(self.lines.swap_remove(place))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use async_trait::async_trait;
    use cdrp_application::copied_files::save;
    use cdrp_application::ports::{CopiedFileError, CopiedFileReader, DownloadStore};
    use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};
    use cdrp_domain::{Permission, Platform};
    use cdrp_presentation::{Brand, FileAction, LocalClock, LocalTime};
    use cdrp_storage::FolderDownloadStore;

    use super::*;
    use crate::phone::{ChosenContents, ChosenFile};

    struct NoClock;

    impl LocalClock for NoClock {
        fn now(&self) -> u64 {
            0
        }
        fn local(&self, _: u64) -> LocalTime {
            LocalTime {
                year: 2026,
                month: 12,
                day: 23,
                hour: 9,
                minute: 14,
            }
        }
    }

    struct Photo;

    impl ChosenContents for Photo {
        fn read(&self, _: u64, _: u32) -> Option<Vec<u8>> {
            None
        }
    }

    fn photos() -> ChosenFiles {
        let photo = |name: &str| ChosenFile {
            name: name.to_owned(),
            size: 100,
            modified: None,
            contents: Arc::new(Photo),
        };
        ChosenFiles::new(vec![photo("gate.jpg"), photo("roof.jpg")]).unwrap()
    }

    /// Files on the computer.
    struct OnComputer {
        list: CopiedList,
        is_over: bool,
    }

    #[async_trait]
    impl CopiedFiles for OnComputer {
        fn list(&self) -> &CopiedList {
            &self.list
        }
        async fn open(
            &self,
            _: usize,
            _: u64,
        ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
            Ok(Box::new(Nothing))
        }
        fn is_over(&self) -> bool {
            self.is_over
        }
    }

    struct Nothing;

    #[async_trait]
    impl CopiedFileReader for Nothing {
        async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
            Ok(None)
        }
    }

    fn on_computer(names: &[&str], is_over: bool) -> Arc<dyn CopiedFiles> {
        with_size(100, names, is_over)
    }

    fn with_size(size: u64, names: &[&str], is_over: bool) -> Arc<dyn CopiedFiles> {
        let entries = names.iter().map(|name| CopiedEntry {
            name: (*name).to_owned(),
            folder: None,
            kind: EntryKind::File { size },
            modified: None,
        });
        Arc::new(OnComputer {
            list: CopiedList::new(entries.collect()).unwrap(),
            is_over,
        })
    }

    fn board() -> Board {
        let presenter = Presenter::new(Brand::default(), Platform::Android, Arc::new(NoClock));
        let mut board = Board::new(Arc::new(presenter));
        let session = SessionId::new();
        board.start(session, "Front desk PC".to_owned(), PermissionSet::all());
        board
    }

    impl Board {
        /// What the screen shows after the last news, and that it is one line.
        fn row(&mut self) -> FileRow {
            let news = self.take_news();
            let last = news.last().expect("the screen has no news").clone();
            assert!(news.iter().all(|row| row.id == last.id), "{news:?}");
            last
        }

        fn saved(&mut self, job: SaveJob, result: Result<(), SaveError>) {
            self.saving_ended(&job.line, job.files.as_ref(), job.saved, result);
        }

        /// News about the chosen files.
        fn pasting(&self, state: TransferState, bytes_done: u64) -> TransferUpdate {
            TransferUpdate {
                copied_here: self.lines.first().map(|line| line.number),
                ..news(TransferDirection::Upload, state, bytes_done)
            }
        }
    }

    fn news(direction: TransferDirection, state: TransferState, bytes_done: u64) -> TransferUpdate {
        TransferUpdate {
            session_id: SessionId::new(),
            transfer_id: TransferId::new(),
            file_name: "gate.jpg".to_owned(),
            pasted_with: Some(1),
            copied_here: None,
            direction,
            bytes_done,
            bytes_total: 200,
            state,
            detail: None,
        }
    }

    // -------------------------------------------------------- saving

    #[test]
    fn save_right_after_cancel_waits_for_the_computer() {
        let mut board = board();
        let (number, _) = board.offer(on_computer(&["plan.pdf"], false));
        let job = board.save(None).unwrap();
        assert!(board.save(None).is_none(), "a second tap starts nothing");
        let line = board.row();
        assert_eq!(board.stop(&line.id), Some(None));
        assert!(job.stop.is_cancelled());
        board.saved(job, Err(SaveError::Stopped));
        assert_eq!(board.row().action, FileAction::Save);

        // The computer has closed the list, but the news of that comes a moment later.
        assert!(board.withdraw(number));
        let (number, job) = board.offer(on_computer(&["plan.pdf"], true));
        assert!(job.is_none());
        assert!(board.save(None).is_none());
        let waiting = board.row();
        assert_eq!((waiting.busy, waiting.action), (true, FileAction::Cancel));

        assert!(board.withdraw(number));
        let (new_number, job) = board.offer(on_computer(&["plan.pdf"], false));
        assert!(job.is_some(), "one tap is enough");
        board.take_away(number);
        assert!(board.is_offered(new_number));
        assert_eq!(board.row().id, line.id);
    }

    #[test]
    fn save_says_so_when_the_computer_does_not_offer_the_files_again() {
        let mut board = board();
        let (number, _) = board.offer(on_computer(&["plan.pdf"], true));
        assert!(board.save(None).is_none());
        board.withdraw(number);
        board.take_away(number);
        let row = board.row();
        assert_eq!(row.name, "The file did not arrive");
        assert_eq!((row.action, row.busy), (FileAction::Close, false));
    }

    #[test]
    fn cancel_while_waiting_for_the_computer_needs_no_answer() {
        let mut board = board();
        board.offer(on_computer(&["plan.pdf"], true));
        assert!(board.save(None).is_none());
        let line = board.row();
        assert_eq!(board.stop(&line.id), Some(None));
        assert_eq!(board.row().action, FileAction::Save);
        assert!(!board.end(), "nothing was on its way");
    }

    #[test]
    fn a_line_that_waits_goes_when_the_files_do() {
        let mut board = board();
        let (number, _) = board.offer(on_computer(&["plan.pdf"], false));
        assert!(board.withdraw(number));
        assert!(!board.withdraw(number));
        assert!(!board.row().over, "they may come again");
        board.take_away(number);
        assert!(board.row().over);
        assert!(board.save(None).is_none());
    }

    #[test]
    fn another_try_shows_what_is_there_already() {
        let mut board = board();
        let (number, _) = board.offer(on_computer(&["a.pdf", "b.pdf"], false));
        let job = board.save(None).unwrap();
        // Whoever saves counts what is written: the first file and half of the second one.
        job.saved.bytes().store(150, Ordering::Relaxed);
        let mut update = news(TransferDirection::Download, TransferState::InProgress, 150);
        assert!(board.update(&update));
        assert_eq!(board.row().percent, 75);
        update.state = TransferState::Failed;
        assert!(board.update(&update));
        assert!(board.take_news().is_empty(), "whoever saves tells the end");
        job.saved.bytes().store(100, Ordering::Relaxed);
        board.saved(job, Err(SaveError::Silent));
        let row = board.row();
        assert_eq!((row.problem, row.action), (true, FileAction::Save));

        // To the core below it is still the same paste.
        let job = board.save(None).unwrap();
        assert_eq!(board.row().percent, 50);
        job.saved.bytes().store(120, Ordering::Relaxed);
        update.state = TransferState::InProgress;
        update.bytes_done = 170;
        assert!(board.update(&update));
        assert_eq!(board.row().percent, 60);
        board.saved(job, Err(SaveError::Changed));
        let note = "A file was changed on Front desk PC. Tap Save again.";
        assert_eq!(board.row().note, note);

        // The files are gone now, so the button goes. The reason stays until somebody reads it.
        board.withdraw(number);
        board.take_away(number);
        let row = board.row();
        assert_eq!((row.problem, row.action), (true, FileAction::Close));
        let note = "A file was changed on Front desk PC. Copy the files again.";
        assert_eq!(row.note, note);
        assert!(board.close(&row.id));
        assert!(board.row().over);
    }

    #[test]
    fn late_news_does_not_wake_a_line_that_has_ended() {
        let mut board = board();
        board.offer(on_computer(&["film.mkv"], false));
        let job = board.save(None).unwrap();
        let update = news(TransferDirection::Download, TransferState::InProgress, 50);
        assert!(board.update(&update));
        board.saved(job, Err(SaveError::Silent));
        assert_eq!(board.row().action, FileAction::Save);
        assert!(board.update(&update), "no other line gets it either");
        assert!(board.take_news().is_empty());
        assert!(board.save(None).is_some());
    }

    #[test]
    fn a_long_pause_between_two_files_does_not_stop_the_news() {
        let mut board = board();
        board.offer(on_computer(&["a.pdf", "b.pdf"], false));
        let job = board.save(None).unwrap();
        let line = board.row().id;
        let mut first = news(TransferDirection::Download, TransferState::InProgress, 100);
        board.update(&first);
        first.state = TransferState::Completed;
        board.update(&first);
        board.take_news();

        let second = news(TransferDirection::Download, TransferState::InProgress, 10);
        job.saved.bytes().store(110, Ordering::Relaxed);
        board.update(&second);
        assert_eq!(board.row().percent, 55);
        assert_eq!(board.stop(&line), Some(Some(second.transfer_id)));
    }

    #[tokio::test]
    async fn what_was_copied_while_the_older_ones_were_saved_can_be_saved_too() {
        let mut board = board();
        let names = ["report.docx"];
        board.offer(on_computer(&names, false));
        let job = board.save(None).unwrap();
        let first = board.row();
        let (number, _) = board.offer(with_size(250, &names, false));
        assert!(board.take_news().is_empty(), "one after the other");
        board.saved(job, Ok(()));
        let news = board.take_news();
        assert_eq!((&news[0].id, news[0].action), (&first.id, FileAction::Show));
        assert!(news[0].note.starts_with("100 bytes"), "{}", news[0].note);
        assert_eq!(news[1].note, "On Front desk PC, 250 bytes");
        assert!(news[1].id != first.id && board.is_offered(number));

        // Copied once more, but not changed: there is nothing left to save.
        let mut job = board.save(None).unwrap();
        let (number, _) = board.offer(with_size(250, &names, false));
        let folder = tempfile::tempdir().unwrap();
        let store: Arc<dyn DownloadStore> =
            Arc::new(FolderDownloadStore::new(folder.path().to_path_buf()));
        let result = save(job.files.as_ref(), &store, &mut job.saved, &job.stop).await;
        assert_eq!(result, Ok(()));
        board.saved(job, Ok(()));
        assert_eq!(board.row().id, news[1].id);
        assert!(!board.is_offered(number));
    }

    #[test]
    fn newer_files_do_not_stop_those_on_their_way() {
        let mut board = board();
        let (old, _) = board.offer(on_computer(&["film.mkv"], false));
        let job = board.save(None).unwrap();
        let film = board.row();
        board.offer(on_computer(&["plan.pdf"], false));
        assert_ne!(board.row().id, film.id);
        assert!(!board.is_offered(old));
        assert!(board.save(None).is_some(), "both are saved");
        board.take_news();

        board.saved(job, Ok(()));
        let row = board.row();
        assert_eq!((row.id, row.action), (film.id, FileAction::Show));
    }

    #[test]
    fn files_on_their_way_are_not_closed() {
        let mut board = board();
        board.offer(on_computer(&["film.mkv"], false));
        let job = board.save(None).unwrap();
        let line = board.row();
        assert!(board.close(&line.id));
        assert!(board.take_news().is_empty() && !job.stop.is_cancelled());
        assert!(!board.close("another line"));
        assert_eq!(board.stop("another line"), None);
    }

    #[test]
    fn the_line_says_whether_a_person_or_the_lock_screen_stopped_it() {
        for (is_over, note) in [
            (true, "It was stopped on Front desk PC."),
            (
                false,
                "Front desk PC does not give it now. Unlock it, then tap Save again.",
            ),
        ] {
            let mut board = board();
            board.offer(on_computer(&["film.mkv"], false));
            let mut job = board.save(None).unwrap();
            job.files = on_computer(&["film.mkv"], is_over);
            board.saved(job, Err(SaveError::Stopped));
            assert_eq!(board.row().note, note);
        }
    }

    // -------------------------------------------------------- pasting

    #[test]
    fn pasted_files_need_no_line_any_more() {
        let mut board = board();
        board.choose(photos());
        let line = board.row();
        let mut update = board.pasting(TransferState::InProgress, 100);
        assert!(board.update(&update));
        assert_eq!(board.row().percent, 50);
        assert!(board.chosen_now().is_some());

        update.state = TransferState::Completed;
        update.bytes_done = 200;
        assert!(board.update(&update));
        let row = board.row();
        assert!(row.over && row.id == line.id);
        assert_eq!(row.note, "200 bytes, sent");
        assert_eq!(board.chosen_now(), None);
        assert!(!board.update(&update), "somebody else shows it");
    }

    #[test]
    fn an_old_paste_is_not_shown_on_the_line_of_newly_chosen_files() {
        let mut board = board();
        board.choose(photos());
        let old = board.pasting(TransferState::InProgress, 100);
        board.forget_chosen();
        board.choose(photos());
        board.take_news();
        assert!(!board.update(&old), "it gets a line of its own");
        assert!(board.take_news().is_empty());
    }

    #[test]
    fn files_that_did_not_all_arrive_can_be_pasted_again() {
        for (state, note) in [
            (
                TransferState::Failed,
                "Keep CrossDesk open until they are there.",
            ),
            (
                TransferState::Completed,
                "Front desk PC did not take all of them.",
            ),
        ] {
            let mut board = board();
            board.choose(photos());
            board.update(&board.pasting(TransferState::InProgress, 100));
            board.update(&board.pasting(state, 100));
            let row = board.row();
            assert_eq!(
                (row.name.as_str(), row.note.as_str()),
                ("Not all files arrived", note)
            );
            assert_eq!(row.action, FileAction::Paste);
            // The person taps it, or the file manager there goes on after a pause.
            board.update(&board.pasting(TransferState::InProgress, 1));
            assert!(board.row().busy);
        }
    }

    #[tokio::test]
    async fn files_that_the_computer_reads_in_two_pastes_are_all_there() {
        let mut board = board();
        let photo = |name: &str| ChosenFile {
            name: name.to_owned(),
            size: 100,
            modified: None,
            contents: Arc::new(Readable),
        };
        let files = vec![photo("gate.jpg"), photo("roof.jpg")];
        board.choose(ChosenFiles::new(files).unwrap());
        let files = board.chosen(board.chosen_now().unwrap()).unwrap();
        for (place, action) in [(0, FileAction::Paste), (1, FileAction::Close)] {
            let mut file = files.open(place, 0).await.unwrap();
            while file.next().await.unwrap().is_some() {}
            board.update(&board.pasting(TransferState::Completed, 100));
            assert_eq!(board.row().action, action);
        }
        assert!(board.lines.is_empty());
    }

    struct Readable;

    impl ChosenContents for Readable {
        fn read(&self, start: u64, length: u32) -> Option<Vec<u8>> {
            let left = 100_u64.saturating_sub(start).min(length.into());
            Some(vec![7; left as usize])
        }
    }

    #[test]
    fn two_quick_taps_paste_once() {
        let mut board = board();
        let start = Instant::now();
        assert!(!board.paste(start), "nothing was chosen");
        board.choose(photos());
        assert!(board.paste(start));
        assert!(!board.paste(start + Duration::from_millis(300)));
        // It was the wrong place, and the person opens another folder.
        let later = start + Duration::from_secs(3);
        assert!(board.paste(later));

        board.update(&board.pasting(TransferState::InProgress, 1));
        assert!(!board.paste(later + DOUBLE_TAP));
        board.update(&board.pasting(TransferState::Failed, 1));
        assert!(board.paste(later + Duration::from_millis(500)));
    }

    #[test]
    fn something_newer_on_the_computer_replaces_chosen_files() {
        let mut board = board();
        board.choose(photos());
        let first = board.row();
        board.forget_chosen();
        assert_eq!(board.chosen_now(), None);
        assert!(board.row().over);
        board.choose(photos());
        assert_ne!(board.row().id, first.id);
        board.offer(on_computer(&["plan.pdf"], false));
        assert_eq!(board.chosen_now(), None);
    }

    // -------------------------------------------------------- it is not possible any more

    #[test]
    fn a_lost_right_takes_back_what_waits_and_explains_what_was_stopped() {
        let mut board = board();
        board.offer(on_computer(&["film.mkv"], false));
        let job = board.save(None).unwrap();
        board.take_news();
        board.allow(PermissionSet::all().without(Permission::FileTransfer));
        assert!(board.take_news().is_empty(), "it is stopped below first");
        board.saved(job, Err(SaveError::Stopped));
        let row = board.row();
        assert!(row.note.contains("does not allow files"), "{}", row.note);
        assert_eq!(row.action, FileAction::Close);

        board.choose(photos());
        board.take_news();
        assert!(!board.switch(false));
        assert!(!board.allow(PermissionSet::all()), "the switch is off");
        assert_eq!(board.chosen_now(), None);
        assert!(board.switch(true));
        assert!(!board.switch(true), "nothing has changed");
    }

    #[test]
    fn a_lost_right_is_the_reason_also_when_its_news_comes_last() {
        let without_files = PermissionSet::all().without(Permission::FileTransfer);
        let note = "Front desk PC does not allow files. Someone there can change that.";

        for is_over in [true, false] {
            let mut board = board();
            let (number, _) = board.offer(on_computer(&["film.mkv"], false));
            let mut job = board.save(None).unwrap();
            job.files = on_computer(&["film.mkv"], is_over);
            board.withdraw(number);
            board.saved(job, Err(SaveError::Stopped));
            assert_eq!(board.row().action, FileAction::Close);
            board.allow(without_files);
            assert_eq!(board.row().note, note);
        }

        let mut board = board();
        board.choose(photos());
        board.update(&board.pasting(TransferState::InProgress, 1));
        board.forget_chosen();
        board.update(&board.pasting(TransferState::Stopped, 1));
        assert_eq!(board.row().note, "It was stopped on Front desk PC.");
        board.allow(without_files);
        assert_eq!(board.row().note, note);
    }

    #[test]
    fn a_lost_right_does_not_replace_another_reason() {
        let mut board = board();
        let (number, _) = board.offer(on_computer(&["film.mkv"], false));
        let job = board.save(None).unwrap();
        board.withdraw(number);
        board.saved(job, Err(SaveError::CannotWrite));
        board.take_news();
        board.allow(PermissionSet::all().without(Permission::FileTransfer));
        assert!(board.take_news().is_empty());
    }

    #[test]
    fn who_only_watches_can_neither_paste_nor_save() {
        let mut board = board();
        board.choose(photos());
        board.update(&board.pasting(TransferState::InProgress, 1));
        board.allow(PermissionSet::all().without(Permission::ControlInput));
        board.update(&board.pasting(TransferState::Stopped, 1));
        let note = "Front desk PC does not let you control it. Someone there can change that.";
        assert_eq!(board.row().note, note);
    }

    #[test]
    fn nothing_is_kept_after_the_visit() {
        let mut board = board();
        board.choose(photos());
        board.offer(on_computer(&["film.mkv"], false));
        let job = board.save(None).unwrap();
        assert!(board.end(), "the film was on its way");
        assert!(job.stop.is_cancelled());
        board.choose(photos());
        assert_eq!(board.chosen_now(), None);
        board.saved(job, Err(SaveError::Stopped));
        assert!(board.take_news().is_empty() && board.lines.is_empty());
    }

    #[test]
    fn only_what_leaving_the_app_has_stopped_is_unfinished() {
        for (error, is_unfinished) in [
            (SaveError::Silent, true),
            (SaveError::Changed, false),
            (SaveError::CannotWrite, false),
        ] {
            let mut board = board();
            board.offer(on_computer(&["film.mkv"], false));
            let job = board.save(None).unwrap();
            board.saved(job, Err(error));
            assert_eq!(board.end(), is_unfinished, "{error}");
        }
    }
}
