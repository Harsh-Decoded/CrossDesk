//! Files on their way in the sessions that are running, in both directions.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cdrp_application::SessionError;
use cdrp_application::ports::{OutgoingFile, PasteProblem, TransferState, TransferUpdate};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{SessionId, TransferId};
use cdrp_presentation::{FileRow, Presenter, Side};
use cdrp_storage::open_outgoing_file;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::sharing::session_id;
use crate::{App, AppListener};

pub(crate) struct Files {
    presenter: Arc<Presenter>,
    listener: Arc<dyn AppListener>,
    lines: Mutex<Lines>,
}

/// One line per file.
#[derive(Default)]
struct Lines {
    /// The oldest first.
    rows: Vec<FileRow>,
    /// Only their files have a line. The last news of a file can come after its session ended.
    running: HashSet<SessionId>,
    /// What the screen was not told yet, the oldest first.
    untold: VecDeque<FileRow>,
    /// Somebody is telling the screen now. That one tells it everything, so that the order is right.
    is_telling: bool,
}

impl Lines {
    fn put(&mut self, session: SessionId, row: FileRow) {
        if !self.running.contains(&session) {
            return;
        }
        if row.over {
            self.rows.retain(|known| known.id != row.id);
        } else if let Some(known) = self.rows.iter_mut().find(|known| known.id == row.id) {
            *known = row.clone();
        } else {
            self.rows.push(row.clone());
        }
        self.untold.push_back(row);
    }
}

impl Files {
    pub fn new(presenter: Arc<Presenter>, listener: Arc<dyn AppListener>) -> Self {
        Self {
            presenter,
            listener,
            lines: Mutex::default(),
        }
    }

    pub fn session_started(&self, session: SessionId) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.running.insert(session);
        }
    }

    pub fn update(&self, update: &TransferUpdate, side: Side) {
        if self.is_new_paste(update) {
            self.take_away_problem(update.session_id);
        }
        self.show(update.session_id, self.presenter.file(update, side));
    }

    fn is_new_paste(&self, update: &TransferUpdate) -> bool {
        let id = update.transfer_id.to_string();
        update.pasted_with.is_some()
            && update.state == TransferState::InProgress
            && self.list().iter().all(|row| row.id != id)
    }

    /// Tells why files were not pasted on `device`, or cannot be pasted here.
    pub fn paste_problem(&self, problem: PasteProblem, session: SessionId, device: &str) {
        self.show(
            session,
            self.presenter.paste_problem(problem, session, device),
        );
    }

    /// A paste works now, so nobody needs to read why the last one did not.
    pub fn take_away_problem(&self, session: SessionId) {
        let id = FileRow::paste_problem_id(session);
        if let Some(problem) = self.list().into_iter().find(|row| row.id == id) {
            let over = true;
            self.show(session, FileRow { over, ..problem });
        }
    }

    fn show(&self, session: SessionId, row: FileRow) {
        self.put(session, row);
        self.tell();
    }

    /// Changes a line. The screen hears it with the next [`Self::tell`].
    pub fn put(&self, session: SessionId, row: FileRow) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.put(session, row);
        }
    }

    /// Never call this while something is locked: the screen can do anything then.
    pub fn tell(&self) {
        let mut is_first = true;
        while let Some(row) = self.next_untold(is_first) {
            is_first = false;
            self.listener.file(&row);
        }
    }

    /// `is_first`: nobody else may be telling the screen.
    fn next_untold(&self, is_first: bool) -> Option<FileRow> {
        let mut lines = self.lines.lock().ok()?;
        if is_first && lines.is_telling {
            return None;
        }
        let row = lines.untold.pop_front();
        lines.is_telling = row.is_some();
        row
    }

    pub fn list(&self) -> Vec<FileRow> {
        self.lines
            .lock()
            .map(|lines| lines.rows.clone())
            .unwrap_or_default()
    }

    pub fn forget_session(&self, session: SessionId) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.running.remove(&session);
            let session = session.to_string();
            lines.rows.retain(|row| row.session_id != session);
            lines.untold.retain(|row| row.session_id != session);
        }
    }

    fn close(&self, file_id: &str) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.rows.retain(|row| row.id != file_id);
        }
    }
}

impl App {
    /// The lines of one session. The whole [`crate::Overview`] would read the activity from the disk.
    pub fn files_of(&self, session_id: &str) -> Vec<FileRow> {
        let mut files = self.files.list();
        files.retain(|row| row.session_id == session_id);
        files
    }

    /// Takes the line of a file that is no longer on its way off the screen.
    pub fn close_file(&self, file_id: &str) {
        self.files.close(file_id);
        self.listener.changed();
    }

    /// Where a received file was saved.
    pub fn received_file(&self, file_id: &str) -> Option<PathBuf> {
        let rows = self.files.list();
        let row = rows.into_iter().find(|row| row.id == file_id)?;
        row.paths.into_iter().next().map(PathBuf::from)
    }

    /// Sends a file to a person who is connected to this device. Ends when the file is there.
    pub async fn send_to_person(&self, session: &str, path: &Path) -> AppResult<()> {
        let id = session_id(session)?;
        let host = self.host().ok_or(AppError::SessionOver)?;
        let file = open(path).await?;
        sent(host.send_file(&id, file).await)
    }

    /// Stops a file to or from a person who is connected to this device.
    pub fn stop_file(&self, file_id: &str) {
        if let (Some(host), Some(id)) = (self.host(), transfer_id(file_id)) {
            host.stop_transfer(&id);
        }
    }
}

/// Sends a file to the device that `session` is connected to. Ends when the file is there.
pub async fn send_file(session: &ViewerSession, path: &Path) -> AppResult<()> {
    let file = open(path).await?;
    sent(session.send_file(file).await)
}

/// Stops a file to or from the device that `session` is connected to.
pub fn stop_file(session: &ViewerSession, file_id: &str) {
    if let Some(id) = transfer_id(file_id) {
        session.stop_transfer(&id);
    }
}

async fn open(path: &Path) -> AppResult<OutgoingFile> {
    open_outgoing_file(path)
        .await
        .map_err(|error| AppError::failed("This file cannot be opened.", error))
}

/// Most problems are already told on the line of the file.
fn sent(result: Result<(), SessionError>) -> AppResult<()> {
    match result {
        Err(SessionError::UnknownSession) => Err(AppError::SessionOver),
        Err(SessionError::NotPermitted) => {
            Err(AppError::invalid("Files are not allowed in this session."))
        }
        Ok(()) | Err(_) => Ok(()),
    }
}

fn transfer_id(text: &str) -> Option<TransferId> {
    Uuid::parse_str(text).ok().map(TransferId::from_uuid)
}

#[cfg(test)]
mod tests {
    use cdrp_domain::Platform;
    use cdrp_domain::transfer::TransferDirection;
    use cdrp_presentation::{Brand, LocalClock, LocalTime};

    use super::*;

    struct NoClock;

    impl LocalClock for NoClock {
        fn now(&self) -> u64 {
            0
        }
        fn local(&self, _: u64) -> LocalTime {
            unreachable!("lines of files have no time")
        }
    }

    /// The screen: what it was told, one after the other.
    #[derive(Default)]
    struct Screen(Mutex<Vec<FileRow>>);

    impl AppListener for Screen {
        fn changed(&self) {}
        fn file(&self, row: &FileRow) {
            self.0.lock().unwrap().push(row.clone());
        }
    }

    fn paste(session: SessionId, state: TransferState) -> TransferUpdate {
        TransferUpdate {
            session_id: session,
            transfer_id: TransferId::from_uuid(Uuid::nil()),
            file_name: "Plans".to_owned(),
            pasted_with: Some(2),
            copied_here: None,
            direction: TransferDirection::Upload,
            bytes_done: 1,
            bytes_total: 2,
            state,
            detail: None,
        }
    }
    #[test]
    fn a_line_goes_away_when_nobody_needs_it_any_more() {
        let screen = Arc::new(Screen::default());
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(NoClock));
        let files = Files::new(Arc::new(presenter), screen.clone());
        let session = SessionId::new();
        let lines = || -> Vec<String> { files.list().into_iter().map(|row| row.name).collect() };
        // What the screen was told since the last time.
        let told = || -> Vec<(String, bool)> {
            let news = std::mem::take(&mut *screen.0.lock().unwrap());
            news.into_iter().map(|row| (row.name, row.over)).collect()
        };
        let problem = || "Files were not pasted".to_owned();
        let plans = || "Plans and 2 more".to_owned();

        files.paste_problem(PasteProblem::NotAllowed, session, "Front desk PC");
        assert!(told().is_empty(), "the session did not start yet");
        files.session_started(session);
        for _ in 0..2 {
            files.paste_problem(PasteProblem::NotAllowed, session, "Front desk PC");
        }
        assert_eq!(lines(), [problem()]);
        assert_eq!(told(), [(problem(), false), (problem(), false)]);

        // Now it works.
        files.update(&paste(session, TransferState::InProgress), Side::Viewer);
        assert_eq!(lines(), [plans()]);
        assert_eq!(told(), [(problem(), true), (plans(), false)]);
        files.update(&paste(session, TransferState::Completed), Side::Viewer);
        assert!(lines().is_empty());
        assert_eq!(told(), [(plans(), true)]);

        // This one stays until somebody closes it.
        files.update(&paste(session, TransferState::Failed), Side::Viewer);
        assert_eq!(lines(), [plans()]);
    }

    /// Somebody wants to paste more while a long paste is running, and has to know why not.
    #[test]
    fn a_paste_that_is_running_does_not_take_the_reason_away() {
        let screen = Arc::new(Screen::default());
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(NoClock));
        let files = Files::new(Arc::new(presenter), screen);
        let session = SessionId::new();
        files.session_started(session);
        files.update(&paste(session, TransferState::InProgress), Side::Viewer);
        files.paste_problem(PasteProblem::TooMany, session, "Front desk PC");
        for state in [TransferState::InProgress, TransferState::Completed] {
            files.update(&paste(session, state), Side::Viewer);
            let lines = files.list();
            let last = lines.last().unwrap();
            assert_eq!(last.name, "Too many files at once");
        }
        files.update(&paste(session, TransferState::InProgress), Side::Viewer);
        assert_eq!(files.list().len(), 1);
    }
}
