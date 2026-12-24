//! What is read of one list, as a person sees it: a paste.
//!
//! Both sides use it: where the files were copied, and where they are pasted.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cdrp_domain::copied_files::{CopiedList, PasteProgress};
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{SessionId, TransferId};
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::ports::{CopiedFileError, OfferedFiles, PasteProblem, TransferState, TransferUpdate};
use crate::sharing::Sharing;
use crate::transfer::{RunningTransfers, UpdateFn};

/// A paste is over when no file of it was open for this long. Nobody says so.
const IDLE_TIME: Duration = Duration::from_secs(30);
/// So long it can still go on after that, if files are missing: a file manager may be asking the
/// person something, or somebody pressed "Pause".
const LONGEST_BREAK: Duration = Duration::from_secs(10 * 60);
/// After Cancel the same files are offered again within this time. The other side has to look them
/// up once more, and a big folder on a network drive takes minutes.
const OFFERED_AGAIN: Duration = Duration::from_secs(10 * 60);
const REPORT_INTERVAL: Duration = Duration::from_millis(200);

pub(crate) type NotGivenFn = Arc<dyn Fn(PasteProblem) + Send + Sync>;

/// What was read in one paste, for the activity log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pasted {
    pub direction: TransferDirection,
    pub files: usize,
    pub bytes: u64,
}

/// The session in which files are copied and pasted.
#[derive(Clone)]
pub(crate) struct FileSession {
    pub id: SessionId,
    pub sharing: Sharing,
    pub over: CancellationToken,
    pub running: Arc<RunningTransfers>,
    pub on_update: UpdateFn,
    pub on_pasted: Arc<dyn Fn(Pasted) + Send + Sync>,
    /// Something was copied on the other side that cannot be pasted here.
    pub on_not_given: NotGivenFn,
    pub control: mpsc::Sender<Body>,
    /// Work that has to end before the session is really over.
    pub tasks: TaskTracker,
}

/// Known only on the side where the files were copied.
#[derive(Clone, Default)]
pub(crate) struct CopiedOnThisSide {
    /// See [`CopiedHere`](crate::ports::CopiedHere).
    pub number: u64,
    /// Set when a file has changed, and when somebody presses Cancel: that ends the paste, but the
    /// files are still on the clipboard.
    pub give_again: Arc<AtomicBool>,
}

/// A list that can be read, by us or by the other side.
#[derive(Clone)]
pub(crate) struct OpenList {
    copy: u64,
    events: mpsc::UnboundedSender<Event>,
    closed: CancellationToken,
    is_pasting: Arc<AtomicBool>,
}

enum Event {
    Opened,
    /// Contents of a file leave this device, or came here.
    Read {
        place: usize,
        length: u64,
    },
    Arrived {
        place: usize,
        start: u64,
        length: u64,
    },
    /// The file is closed again.
    Closed {
        place: usize,
        error: Option<CopiedFileError>,
    },
    /// Somebody looked into an empty file, and it is still empty.
    EmptyFileRead {
        place: usize,
    },
    /// Something newer was copied.
    Replaced,
    /// Somebody pressed Cancel on the other side.
    StoppedThere,
    /// What is on the clipboard here. It leaves the clipboard when the list is closed.
    Offered(Arc<dyn OfferedFiles>),
}

impl OpenList {
    pub(crate) fn new(
        session: &FileSession,
        copy: u64,
        list: &CopiedList,
        direction: TransferDirection,
        copied_here: Option<CopiedOnThisSide>,
    ) -> Self {
        let (events, receiver) = mpsc::unbounded_channel();
        let open = Self {
            copy,
            events,
            closed: CancellationToken::new(),
            is_pasting: Arc::default(),
        };
        let watcher = Watcher {
            session: session.clone(),
            copy,
            copied_here,
            direction,
            title: list.title(),
            list: list.clone(),
            closed: open.closed.clone(),
            is_pasting: Arc::clone(&open.is_pasting),
            is_replaced: false,
            offered: None,
            paste: None,
            may_go_on_until: None,
        };
        session.tasks.spawn(watcher.run(receiver));
        open
    }

    pub(crate) const fn copy(&self) -> u64 {
        self.copy
    }

    /// Fires when nothing of the list can be read any more.
    pub(crate) const fn closed(&self) -> &CancellationToken {
        &self.closed
    }

    /// The list is closed, and its files are off the clipboard.
    pub(crate) fn is_over(&self) -> bool {
        self.events.is_closed()
    }

    pub(crate) fn is_pasting(&self) -> bool {
        self.is_pasting.load(Ordering::Relaxed)
    }

    /// Something newer was copied. A paste that is running goes on.
    pub(crate) fn replace(&self) {
        self.tell(Event::Replaced);
    }

    pub(crate) fn stop_from_there(&self) {
        self.tell(Event::StoppedThere);
    }

    pub(crate) fn offered(&self, files: Arc<dyn OfferedFiles>) {
        self.tell(Event::Offered(files));
    }

    /// `bytes`: how much there is to read. An empty file is no paste of its own.
    pub(crate) fn open_file(&self, place: usize, bytes: u64) -> FileInPaste {
        let counts = bytes > 0;
        if counts {
            self.tell(Event::Opened);
        }
        FileInPaste {
            place,
            list: self.clone(),
            counts,
            error: None,
        }
    }

    /// `false`: the list is over, and nobody hears it.
    fn tell(&self, event: Event) -> bool {
        self.events.send(event).is_ok()
    }
}

/// A file that is being read. It counts as closed when this is dropped.
pub(crate) struct FileInPaste {
    place: usize,
    list: OpenList,
    /// The paste knows that it is open.
    counts: bool,
    error: Option<CopiedFileError>,
}

impl FileInPaste {
    /// Tell this before the contents leave the device: whoever takes them does not have to say
    /// that they arrived. After an error they must not leave, because the activity log is written.
    pub(crate) fn read(&self, length: u64) -> Result<(), CopiedFileError> {
        let place = self.place;
        let is_heard = self.list.tell(Event::Read { place, length });
        is_heard.then_some(()).ok_or(CopiedFileError::Stopped)
    }

    pub(crate) fn arrived(&self, start: u64, length: u64) {
        self.list.tell(Event::Arrived {
            place: self.place,
            start,
            length,
        });
    }

    pub(crate) fn failed(&mut self, error: CopiedFileError) {
        if !std::mem::replace(&mut self.counts, true) {
            self.list.tell(Event::Opened);
        }
        self.error = Some(error);
    }
}

impl Drop for FileInPaste {
    fn drop(&mut self) {
        let (place, error) = (self.place, self.error);
        self.list.tell(if self.counts {
            Event::Closed { place, error }
        } else {
            Event::EmptyFileRead { place }
        });
    }
}

/// Follows one list for as long as it can be read.
struct Watcher {
    session: FileSession,
    copy: u64,
    /// `None` when the files were copied on the other side.
    copied_here: Option<CopiedOnThisSide>,
    direction: TransferDirection,
    /// The first name, and how many more there are.
    title: (String, usize),
    list: CopiedList,
    closed: CancellationToken,
    is_pasting: Arc<AtomicBool>,
    /// Something newer was copied.
    is_replaced: bool,
    offered: Option<Arc<dyn OfferedFiles>>,
    paste: Option<Paste>,
    /// Nothing is read now, but a program may still be pasting: it only waits, or empty files are
    /// left, and nobody can tell whether all of those were read.
    may_go_on_until: Option<Instant>,
}

/// It has one line on the screen, whatever happens to its files.
struct Paste {
    id: TransferId,
    progress: PasteProgress,
    open_files: usize,
    last_read: Instant,
    /// What went wrong with files, and was not mended by another try.
    problems: HashMap<usize, TransferState>,
    shown: TransferState,
    last_report: Instant,
    /// Fires when somebody presses Cancel here. That is possible only while it is shown as running.
    stop: CancellationToken,
}

impl Paste {
    /// How it ends if nothing more is read.
    fn end(&self) -> TransferState {
        let mut problems = self.problems.values();
        if self.problems.is_empty() {
            TransferState::Completed
        } else if problems.any(|problem| *problem == TransferState::Failed) {
            TransferState::Failed
        } else {
            TransferState::Stopped
        }
    }

    fn is_shown_as_running(&self) -> bool {
        self.shown == TransferState::InProgress
    }

    fn is_complete(&self) -> bool {
        self.open_files == 0 && self.problems.is_empty() && self.progress.is_complete()
    }
}

/// Why a list cannot be read any more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Replaced,
    NotAllowed,
    StoppedHere,
    StoppedThere,
}

impl Watcher {
    async fn run(mut self, mut events: mpsc::UnboundedReceiver<Event>) {
        let end = self.follow(&mut events).await;
        // From here on nobody reads any more.
        self.closed.cancel();
        self.hear_the_rest(&mut events).await;
        let tell_the_other_side = match end {
            End::StoppedHere => true,
            // It does not know when the clipboard is switched off here.
            End::NotAllowed => self.paste.is_some(),
            End::StoppedThere | End::Replaced => false,
        };
        if tell_the_other_side {
            let stopped = pb::PasteStopped {
                copy: self.copy,
                mine: self.copied_here.is_some(),
            };
            let _ = self.session.control.try_send(Body::PasteStopped(stopped));
        }
        if self.paste.as_ref().is_some_and(Paste::is_shown_as_running) {
            self.show_end(TransferState::Stopped);
        }
        self.end_paste();

        let by_a_person = matches!(end, End::StoppedHere | End::StoppedThere);
        if by_a_person && !self.is_replaced {
            match &self.copied_here {
                Some(copied) => copied.give_again.store(true, Ordering::Relaxed),
                None => self.until_offered_again(&mut events).await,
            }
        }
        if let Some(offered) = self.offered.take() {
            // Taking files off the clipboard can take a moment.
            let _ = tokio::task::spawn_blocking(move || drop(offered)).await;
        }
    }

    /// Until then the files stay on the clipboard, although nobody can read them. It tells whether
    /// somebody copied something else here meanwhile.
    async fn until_offered_again(&self, events: &mut mpsc::UnboundedReceiver<Event>) {
        let replaced = async {
            while let Some(event) = events.recv().await {
                if matches!(event, Event::Replaced) {
                    return;
                }
            }
        };
        tokio::select! {
            () = self.session.over.cancelled() => {}
            _ = self.session.sharing.until_off() => {}
            _ = tokio::time::timeout(OFFERED_AGAIN, replaced) => {}
        }
    }

    async fn follow(&mut self, events: &mut mpsc::UnboundedReceiver<Event>) -> End {
        let sharing = self.session.sharing.clone();
        let over = self.session.over.clone();
        let not_allowed = async {
            tokio::select! {
                () = over.cancelled() => {}
                _ = sharing.until_off() => {}
            }
        };
        tokio::pin!(not_allowed);
        loop {
            if self.is_replaced && self.paste.is_none() && self.may_go_on_until.is_none() {
                return End::Replaced;
            }
            tokio::select! {
                biased;
                () = &mut not_allowed => return End::NotAllowed,
                () = stopped_here(self.paste.as_ref()) => return End::StoppedHere,
                () = nobody_reads(self.paste.as_ref()) => self.nobody_reads_on(),
                () = until(self.may_go_on_until) => self.may_go_on_until = None,
                event = events.recv() => match event {
                    Some(Event::StoppedThere) => return End::StoppedThere,
                    Some(event) => self.hear(event),
                    None => return End::Replaced,
                }
            }
        }
    }

    /// What was read just before the end belongs into the activity log, too.
    async fn hear_the_rest(&mut self, events: &mut mpsc::UnboundedReceiver<Event>) {
        let gives = self.copied_here.is_some();
        if gives {
            // Now `FileInPaste::read` fails, so nothing leaves that is not counted.
            events.close();
        }
        loop {
            let event = if gives {
                events.recv().await
            } else {
                events.try_recv().ok()
            };
            match event {
                Some(event) => self.hear(event),
                None => return,
            }
        }
    }

    fn hear(&mut self, event: Event) {
        match event {
            Event::Opened => self.file_opened(),
            Event::Read { place, length } => self.read(place, length),
            Event::Arrived {
                place,
                start,
                length,
            } => self.arrived(place, start, length),
            Event::Closed { place, error } => self.file_closed(place, error),
            Event::EmptyFileRead { place } => self.empty_file_read(place),
            Event::Offered(offered) => self.offered = Some(offered),
            Event::Replaced => self.replaced(),
            // It has ended already.
            Event::StoppedThere => {}
        }
    }

    fn replaced(&mut self) {
        self.is_replaced = true;
        if let Some(offered) = self.offered.clone() {
            // The next Ctrl+V does not mean these any more.
            tokio::task::spawn_blocking(move || offered.withdraw());
        }
    }

    fn file_opened(&mut self) {
        self.may_go_on_until = None;
        if let Some(paste) = &mut self.paste {
            paste.open_files += 1;
            return;
        }
        let id = TransferId::new();
        self.paste = Some(Paste {
            id,
            progress: PasteProgress::new(&self.list),
            open_files: 1,
            last_read: Instant::now(),
            problems: HashMap::new(),
            shown: TransferState::InProgress,
            last_report: Instant::now(),
            stop: self.session.running.add(id),
        });
        self.is_pasting.store(true, Ordering::Relaxed);
        self.report();
    }

    fn read(&mut self, place: usize, length: u64) {
        if let Some(paste) = &mut self.paste {
            paste.progress.read(place, length);
        }
    }

    fn arrived(&mut self, place: usize, start: u64, length: u64) {
        let Some(paste) = &mut self.paste else {
            return;
        };
        paste.progress.arrived(place, start, length);
        if paste.last_report.elapsed() < REPORT_INTERVAL {
            return;
        }
        paste.last_report = Instant::now();
        if !paste.is_shown_as_running() {
            // One file failed, and now others arrive.
            paste.shown = TransferState::InProgress;
            paste.stop = self.session.running.add(paste.id);
        }
        self.report();
    }

    fn file_closed(&mut self, place: usize, error: Option<CopiedFileError>) {
        if error == Some(CopiedFileError::Changed) && !self.is_replaced {
            // The next list has the new size.
            if let Some(copied) = &self.copied_here {
                copied.give_again.store(true, Ordering::Relaxed);
            }
        }
        let Some(paste) = &mut self.paste else {
            return;
        };
        paste.open_files = paste.open_files.saturating_sub(1);
        paste.last_read = Instant::now();
        let problem = error.map(|error| match error {
            // The other side does not give them any more, or not now.
            CopiedFileError::Stopped => TransferState::Stopped,
            _ => TransferState::Failed,
        });
        if let Some(problem) = problem {
            paste.problems.insert(place, problem);
            // The person has to know now, also when other files follow.
            let end = paste.end();
            self.show_end(end);
            return;
        }
        if paste.progress.has_all_of(place) {
            paste.problems.remove(&place);
        }
        self.end_if_complete();
    }

    fn empty_file_read(&mut self, place: usize) {
        let now = Instant::now();
        if let Some(paste) = &mut self.paste {
            paste.last_read = now;
            paste.problems.remove(&place);
            self.end_if_complete();
        } else {
            self.may_go_on_until = self.may_go_on_until.max(Some(now + IDLE_TIME));
        }
    }

    fn end_if_complete(&mut self) {
        if self.paste.as_ref().is_some_and(Paste::is_complete) {
            self.show_end(TransferState::Completed);
            self.end_paste();
            self.may_go_on_until = Some(Instant::now() + IDLE_TIME);
        }
    }

    fn nobody_reads_on(&mut self) {
        let Some(paste) = &self.paste else {
            return;
        };
        if !paste.progress.is_complete() {
            self.may_go_on_until = Some(paste.last_read + LONGEST_BREAK);
        }
        let end = paste.end();
        self.show_end(end);
        self.end_paste();
    }

    fn show_end(&mut self, end: TransferState) {
        let Some(paste) = &mut self.paste else {
            return;
        };
        let was = std::mem::replace(&mut paste.shown, end);
        if was == TransferState::InProgress {
            // First: whoever reads that it is over must not be able to stop it any more.
            self.session.running.remove(&paste.id);
        }
        if was != end {
            self.report();
        }
    }

    fn end_paste(&mut self) {
        self.is_pasting.store(false, Ordering::Relaxed);
        let Some(paste) = self.paste.take() else {
            return;
        };
        let pasted = Pasted {
            direction: self.direction,
            files: paste.progress.files_read(&self.list),
            bytes: paste.progress.bytes_read(),
        };
        if pasted.files > 0 {
            (self.session.on_pasted)(pasted);
        }
    }

    fn report(&self) {
        let Some(paste) = &self.paste else {
            return;
        };
        let (first, more) = &self.title;
        (self.session.on_update)(TransferUpdate {
            session_id: self.session.id,
            transfer_id: paste.id,
            file_name: first.clone(),
            pasted_with: Some(*more),
            copied_here: self.copied_here.as_ref().map(|copied| copied.number),
            direction: self.direction,
            bytes_done: paste.progress.bytes_done(),
            bytes_total: paste.progress.bytes_total(),
            state: paste.shown,
            detail: None,
        });
    }
}

async fn stopped_here(paste: Option<&Paste>) {
    match paste {
        Some(paste) => paste.stop.cancelled().await,
        None => std::future::pending().await,
    }
}

async fn nobody_reads(paste: Option<&Paste>) {
    let nobody = paste.filter(|paste| paste.open_files == 0);
    until(nobody.map(|paste| paste.last_read + IDLE_TIME)).await;
}

/// Never ends without a time.
async fn until(time: Option<Instant>) {
    match time {
        Some(time) => tokio::time::sleep_until(time).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use cdrp_domain::copied_files::{CopiedEntry, EntryKind};
    use cdrp_domain::{Permission, PermissionSet};
    use tokio::sync::watch;

    use super::*;

    const DOWNLOAD: TransferDirection = TransferDirection::Download;

    struct Copied {
        session: FileSession,
        open: OpenList,
        pasted: Arc<Mutex<Vec<Pasted>>>,
        /// The session is over when nobody has these any more.
        _held: (watch::Sender<PermissionSet>, watch::Sender<bool>),
    }

    /// One file of 1000 bytes that was copied on this device.
    fn copied() -> Copied {
        let (permissions, allowed) = watch::channel(PermissionSet::all());
        let (switch, switched_on) = watch::channel(true);
        let pasted = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&pasted);
        let session = FileSession {
            id: SessionId::new(),
            sharing: Sharing::new(Permission::FileTransfer, allowed, switched_on),
            over: CancellationToken::new(),
            running: Arc::default(),
            on_update: Arc::new(|_| {}),
            on_pasted: Arc::new(move |now| log.lock().unwrap().push(now)),
            on_not_given: Arc::new(|_| {}),
            control: mpsc::channel(8).0,
            tasks: TaskTracker::new(),
        };
        let file = CopiedEntry {
            name: "contract.pdf".to_owned(),
            folder: None,
            kind: EntryKind::File { size: 1_000 },
            modified: None,
        };
        let list = CopiedList::new(vec![file]).unwrap();
        let open = OpenList::new(
            &session,
            1,
            &list,
            DOWNLOAD,
            Some(CopiedOnThisSide::default()),
        );
        Copied {
            session,
            open,
            pasted,
            _held: (permissions, switch),
        }
    }

    /// On a busy computer the session is over before the watcher hears that something was read.
    #[tokio::test]
    async fn what_left_just_before_the_end_is_in_the_log() {
        let copied = copied();
        let file = copied.open.open_file(0, 1_000);
        file.read(1_000).unwrap();
        copied.session.over.cancel();
        copied.session.tasks.close();
        copied.session.tasks.wait().await;
        let expected = Pasted {
            direction: DOWNLOAD,
            files: 1,
            bytes: 1_000,
        };
        assert_eq!(*copied.pasted.lock().unwrap(), [expected]);
        // Now it would not be in the log.
        assert_eq!(file.read(1_000), Err(CopiedFileError::Stopped));
    }
}
