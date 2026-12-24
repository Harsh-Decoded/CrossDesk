//! The clipboard of a phone in one session, as the core below sees it. It has a place for files,
//! which the system of a phone does not have: the lines on the screen.

use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use cdrp_application::copied_files::{SaveError, save};
use cdrp_application::ports::{
    ClipboardPort, CopiedFiles, CopiedFilesPorts, CopiedHere, DownloadStore, FileClipboardPort,
    ListError, LocalFilesPort, OfferedFiles, PasteProblem, SystemError, TransferUpdate,
};
use cdrp_domain::{PermissionSet, SessionId, TransferId};
use cdrp_presentation::Presenter;
use tokio::runtime::Handle;

use super::board::Board;
use super::chosen::ChosenFiles;
use super::line::SaveJob;
use crate::files::Files;

/// The same files often come again at once, for example after "Cancel". Until then the line stays,
/// so that it does not flicker.
const COME_AGAIN: Duration = Duration::from_millis(400);
/// The computer refuses files at once when somebody stops them there or takes a right away. Which
/// of the two it was, and that it was not its lock screen, is told by messages that can come a
/// moment later.
const NEWS_OF_THE_REASON: Duration = Duration::from_millis(300);

pub(crate) struct PhoneClipboard {
    this: Weak<Self>,
    /// Locked for a moment only. Nothing outside this crate is called meanwhile.
    board: Mutex<Board>,
    files: Arc<Files>,
    /// The clipboard of the phone, which has only text.
    text: Arc<dyn ClipboardPort>,
    downloads: Arc<dyn DownloadStore>,
    runtime: Handle,
}

impl PhoneClipboard {
    pub fn new(
        presenter: Arc<Presenter>,
        files: Arc<Files>,
        text: Arc<dyn ClipboardPort>,
        downloads: Arc<dyn DownloadStore>,
        runtime: Handle,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            board: Mutex::new(Board::new(presenter)),
            files,
            text,
            downloads,
            runtime,
        })
    }

    pub fn ports(self: &Arc<Self>) -> CopiedFilesPorts {
        CopiedFilesPorts {
            clipboard: self.clone(),
            local: self.clone(),
        }
    }

    // ------------------------------------------------------------ what happens in the session

    /// `device` is the computer on the other side.
    pub fn session_started(&self, id: SessionId, device: String, permissions: PermissionSet) {
        self.on_board(|board| board.start(id, device, permissions));
    }

    pub fn allow(&self, permissions: PermissionSet) {
        if self.on_board(|board| board.allow(permissions)) {
            self.take_away_problem();
        }
    }

    /// `false`: these files have no line of this phone.
    pub fn update(&self, update: &TransferUpdate) -> bool {
        update.pasted_with.is_some() && self.on_board(|board| board.update(update))
    }

    /// Lets go of all files. Returns whether something was on its way and is not there.
    pub fn session_ended(&self) -> bool {
        self.on_board(Board::end)
    }

    // ------------------------------------------------------------ what the person does

    pub(super) fn choose(&self, files: ChosenFiles) {
        self.take_away_problem();
        self.on_board(|board| board.choose(files));
    }

    /// The person tapped "Paste". Returns whether to press the keys.
    pub(super) fn paste(&self, now: Instant) -> bool {
        self.on_board(|board| board.paste(now))
    }

    pub(super) fn save(&self, free_bytes: Option<u64>) {
        self.take_away_problem();
        if let Some(job) = self.on_board(|board| board.save(free_bytes)) {
            self.start(job);
        }
    }

    pub(super) fn stop(&self, line: &str) -> Option<Option<TransferId>> {
        self.on_board(|board| board.stop(line))
    }

    pub(super) fn close(&self, line: &str) -> bool {
        self.on_board(|board| board.close(line))
    }

    pub(super) fn switch(&self, is_on: bool) {
        if self.on_board(|board| board.switch(is_on)) {
            self.take_away_problem();
        }
    }

    pub(super) fn show_problem(&self, problem: PasteProblem) {
        let session = self.on_board(|board| {
            let (id, device) = board.session()?;
            Some((id, device.to_owned()))
        });
        if let Some((id, device)) = session {
            self.files.paste_problem(problem, id, &device);
        }
    }

    /// The person goes on, so nobody needs to read why it did not work before.
    pub(super) fn take_away_problem(&self) {
        let session = self.on_board(|board| board.session().map(|(id, _)| id));
        if let Some(id) = session {
            self.files.take_away_problem(id);
        }
    }

    // ------------------------------------------------------------

    /// Changes the lines, and then tells the screen.
    fn on_board<T>(&self, act: impl FnOnce(&mut Board) -> T) -> T {
        let mut board = match self.board.lock() {
            Ok(board) => board,
            Err(poisoned) => poisoned.into_inner(),
        };
        let result = act(&mut board);
        if let Some((session, _)) = board.session() {
            let news = board.take_news();
            news.into_iter()
                .for_each(|row| self.files.put(session, row));
        }
        drop(board);
        self.files.tell();
        result
    }

    /// Saves files in the background.
    fn start(&self, job: SaveJob) {
        let Some(this) = self.this.upgrade() else {
            return;
        };
        self.runtime.spawn(async move {
            let SaveJob {
                line,
                files,
                mut saved,
                stop,
            } = job;
            let result = save(files.as_ref(), &this.downloads, &mut saved, &stop).await;
            if result == Err(SaveError::Stopped) && !stop.is_cancelled() {
                tokio::time::sleep(NEWS_OF_THE_REASON).await;
            }
            this.on_board(|board| board.saving_ended(&line, files.as_ref(), saved, result));
        });
    }

    fn withdraw(self: &Arc<Self>, number: u64) {
        if self.on_board(|board| board.withdraw(number)) {
            let this = Arc::clone(self);
            self.runtime.spawn(async move {
                tokio::time::sleep(COME_AGAIN).await;
                this.on_board(|board| board.take_away(number));
            });
        }
    }
}

impl ClipboardPort for PhoneClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        self.text.read_text()
    }

    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        self.on_board(Board::forget_chosen);
        self.text.write_text(text)
    }
}

impl FileClipboardPort for PhoneClipboard {
    fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError> {
        let chosen = self.on_board(|board| board.chosen_now());
        Ok(chosen.map(|copy| CopiedHere {
            copy,
            paths: Vec::new(),
        }))
    }

    fn offer(&self, files: Arc<dyn CopiedFiles>) -> Result<Box<dyn OfferedFiles>, SystemError> {
        let ended = || SystemError::Other("the session is over".to_owned());
        let clipboard = self.this.upgrade().ok_or_else(ended)?;
        let (number, job) = self.on_board(|board| board.offer(files));
        if let Some(job) = job {
            self.start(job);
        }
        Ok(Box::new(Offered { clipboard, number }))
    }

    /// Somebody looks at this phone: otherwise its system stops the app after a moment.
    fn is_locked(&self) -> bool {
        false
    }

    fn is_apart_from_text(&self) -> bool {
        true
    }
}

impl LocalFilesPort for PhoneClipboard {
    fn list(&self, copied: &CopiedHere) -> Result<Arc<dyn CopiedFiles>, ListError> {
        let chosen = self.on_board(|board| board.chosen(copied.copy));
        Ok(chosen.ok_or(ListError::Nothing)?)
    }
}

/// Files of the computer that can be saved.
struct Offered {
    clipboard: Arc<PhoneClipboard>,
    number: u64,
}

impl OfferedFiles for Offered {
    fn is_on_clipboard(&self) -> bool {
        self.clipboard
            .on_board(|board| board.is_offered(self.number))
    }

    fn withdraw(&self) {
        self.clipboard.withdraw(self.number);
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        self.withdraw();
    }
}

#[cfg(test)]
impl PhoneClipboard {
    /// The number of the copy, if it can be pasted.
    pub fn choose_a_photo(&self) -> Option<u64> {
        struct Photo;
        impl crate::ChosenContents for Photo {
            fn read(&self, _: u64, _: u32) -> Option<Vec<u8>> {
                None
            }
        }
        let photo = crate::ChosenFile {
            name: "gate.jpg".to_owned(),
            size: 5,
            modified: None,
            contents: Arc::new(Photo),
        };
        self.choose(ChosenFiles::new(vec![photo]).unwrap());
        self.on_board(|board| board.chosen_now())
    }

    pub fn tap_save(&self) {
        self.save(None);
    }
}
