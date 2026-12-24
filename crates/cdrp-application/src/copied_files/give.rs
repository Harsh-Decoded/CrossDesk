//! Lets the other device read what was copied on this one.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_domain::copied_files::{BadList, CopiedList, NameRules};
use cdrp_domain::transfer::TransferDirection;
use cdrp_protocol::convert::{copied_entry_to_wire, entry_place};
use cdrp_protocol::pb::copied_file_piece::Body as PieceBody;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::paste::{CopiedOnThisSide, FileInPaste, FileSession, OpenList};
use super::{SILENCE, not_given_to_wire};
use crate::error::SessionError;
use crate::ports::{
    ByteReceiver, ByteSender, CopiedFileError, CopiedFiles, CopiedFilesPorts, CopiedHere,
    ListError, PasteProblem, PeerConnection, SystemError,
};
use crate::sharing::Sharing;

const MAX_LIST_BYTES: usize = StreamKind::CopiedFileList.max_message_bytes();
const MAX_FILE_BYTES: usize = StreamKind::CopiedFile.max_message_bytes();
/// Entries in one message. Even with the longest names there is room for them.
const ENTRIES_AT_ONCE: usize = 500;
/// The other side makes a pause after [`SILENCE`] when nobody there reads. This is longer.
const NOT_TAKEN: Duration = Duration::from_secs(60);
/// How long to tell the other side how a file ended.
const END_TIME: Duration = Duration::from_secs(2);

/// What a [`Giver`] works with.
pub(super) struct GiverParts {
    pub connection: Arc<dyn PeerConnection>,
    pub ports: CopiedFilesPorts,
    pub session: FileSession,
    pub direction: TransferDirection,
    /// For the names on the other device.
    pub rules_there: NameRules,
    pub in_use: bool,
    pub copies: Arc<AtomicU64>,
}

pub(crate) struct Giver {
    connection: Arc<dyn PeerConnection>,
    ports: CopiedFilesPorts,
    session: FileSession,
    direction: TransferDirection,
    rules_there: NameRules,
    /// Whether the person here is at the session. Otherwise the other side does not have to know
    /// what they copy.
    in_use: watch::Sender<bool>,
    /// Counts everything that is copied here, text too.
    copies: Arc<AtomicU64>,
    /// The newest one, and older ones with a paste that is still running.
    lists: Mutex<Vec<Given>>,
    /// The last copy that was not given, by the number of the clipboard.
    not_given: Mutex<Option<(u64, PasteProblem)>>,
    /// The next look at the clipboard makes a new list of the same files: one of them changed, or
    /// somebody stopped the paste.
    give_again: Arc<AtomicBool>,
}

#[derive(Clone)]
struct Given {
    files: Arc<dyn CopiedFiles>,
    open: OpenList,
}

impl Giver {
    pub(super) fn new(parts: GiverParts) -> Self {
        Self {
            connection: parts.connection,
            ports: parts.ports,
            session: parts.session,
            direction: parts.direction,
            rules_there: parts.rules_there,
            in_use: watch::Sender::new(parts.in_use),
            copies: parts.copies,
            lists: Mutex::default(),
            not_given: Mutex::default(),
            give_again: Arc::default(),
        }
    }

    pub(crate) const fn sharing(&self) -> &Sharing {
        &self.session.sharing
    }

    pub(crate) fn set_in_use(&self, in_use: bool) {
        self.in_use
            .send_if_modified(|now| std::mem::replace(now, in_use) != in_use);
    }

    /// Something was copied here just now, so the next look must not wait.
    pub(crate) fn look_now(&self) {
        self.in_use.send_modify(|_| {});
    }

    /// Files on the clipboard here that were copied here. Fails when the clipboard cannot be read.
    pub(crate) async fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError> {
        let clipboard = Arc::clone(&self.ports.clipboard);
        let copied = tokio::task::spawn_blocking(move || clipboard.copied_here()).await;
        copied.map_err(|error| SystemError::Other(error.to_string()))?
    }

    /// `None` when these files can be pasted on the other side, or soon can.
    pub(crate) fn why_not_given(&self, copied: &CopiedHere) -> Option<PasteProblem> {
        let last = self.not_given.lock().ok()?;
        last.filter(|(copy, _)| *copy == copied.copy)
            .map(|(_, why)| why)
    }

    fn do_not_give(&self, copy: u64, why: PasteProblem) {
        if let Ok(mut last) = self.not_given.lock() {
            *last = Some((copy, why));
        }
    }

    /// Somebody pressed Cancel on the other side.
    pub(crate) fn stop(&self, copy: u64) {
        self.lists_now(|lists| {
            let given = lists.iter().find(|given| given.open.copy() == copy);
            given.inspect(|given| given.open.stop_from_there());
        });
    }

    fn lists_now<T>(&self, act: impl FnOnce(&mut Vec<Given>) -> T) -> Option<T> {
        let mut lists = self.lists.lock().ok()?;
        lists.retain(|given| !given.open.closed().is_cancelled());
        Some(act(&mut lists))
    }

    /// Nothing new can be read of the lists until now. A paste that is running goes on.
    fn replace_lists(&self) {
        self.lists_now(|lists| lists.iter().for_each(|given| given.open.replace()));
    }

    /// `again`: the other side had a list of the same files before.
    async fn give(self: Arc<Self>, copy: u64, copied: CopiedHere, again: bool) {
        let (giver, number) = (Arc::clone(&self), copied.copy);
        let listed = tokio::task::spawn_blocking(move || giver.list(&copied)).await;
        let files = match listed {
            Ok(Ok(files)) => files,
            Ok(Err(why)) => {
                self.do_not_give(number, why);
                return self.send_list(copy, GivenList::Nothing(Some(why))).await;
            }
            Err(error) => {
                tracing::warn!(%error, "copied files cannot be listed");
                return self.send_list(copy, GivenList::Nothing(None)).await;
            }
        };
        let list = files.list().clone();
        let copied_here = Some(CopiedOnThisSide {
            number,
            give_again: Arc::clone(&self.give_again),
        });
        let given = Given {
            open: OpenList::new(&self.session, copy, &list, self.direction, copied_here),
            files,
        };
        let closed = given.open.closed().clone();
        self.lists_now(|lists| lists.push(given));
        self.session.tasks.spawn(Arc::clone(&self).let_go(closed));
        self.send_list(copy, GivenList::Files { list, again }).await;
    }

    /// Forgets files as soon as nobody can read them any more. On a phone they can take a lot of
    /// room.
    async fn let_go(self: Arc<Self>, closed: CancellationToken) {
        closed.cancelled().await;
        self.lists_now(|_| {});
    }

    fn list(&self, copied: &CopiedHere) -> Result<Arc<dyn CopiedFiles>, PasteProblem> {
        let files = self.ports.local.list(copied).map_err(|error| match error {
            ListError::Bad(BadList::TooMany) => PasteProblem::TooMany,
            ListError::Unreadable => PasteProblem::Unreadable,
            ListError::Bad(_) | ListError::Nothing => PasteProblem::NothingToCopy,
        })?;
        if files.list().paths_fit(self.rules_there) {
            Ok(files)
        } else {
            Err(PasteProblem::PathTooLong)
        }
    }

    async fn send_list(&self, copy: u64, given: GivenList) {
        let (entries, not_given, again) = match &given {
            GivenList::Files { list, again } => (list.entries(), None, *again),
            GivenList::Nothing(why) => (&[][..], *why, false),
        };
        let not_given = not_given.map_or(pb::NotGiven::Unspecified, not_given_to_wire);
        let parts = entries.len().div_ceil(ENTRIES_AT_ONCE).max(1);
        let sending = async {
            let mut send = self
                .connection
                .open_unidirectional(StreamKind::CopiedFileList)
                .await?;
            for part in 0..parts {
                let entries = entries.iter().skip(part * ENTRIES_AT_ONCE);
                let message = pb::CopiedFileList {
                    copy,
                    entries: entries
                        .take(ENTRIES_AT_ONCE)
                        .map(copied_entry_to_wire)
                        .collect(),
                    last: part + 1 == parts,
                    not_given: not_given.into(),
                    again,
                };
                write_message(&mut send, &message, MAX_LIST_BYTES).await?;
            }
            let _ = send.shutdown().await;
            Ok::<(), SessionError>(())
        };
        match tokio::time::timeout(NOT_TAKEN, sending).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::debug!(%error, "a list of files was not sent"),
            Err(_) => tracing::debug!("the other side does not take a list of files"),
        }
    }

    /// Answers one request of the other side for a file.
    pub(crate) async fn serve(&self, mut send: ByteSender, recv: ByteReceiver) {
        let end = match self.send_file(&mut send, recv).await {
            Ok(()) => pb::CopiedFileEnd::Complete,
            Err(CopiedFileError::Changed) => pb::CopiedFileEnd::Changed,
            Err(CopiedFileError::Unreadable) => pb::CopiedFileEnd::Unspecified,
            Err(CopiedFileError::Stopped | CopiedFileError::Silent) => pb::CopiedFileEnd::Refused,
        };
        let telling = async {
            let _ = write_piece(&mut send, PieceBody::End(end.into())).await;
            let _ = send.shutdown().await;
        };
        let _ = tokio::time::timeout(END_TIME, telling).await;
    }

    async fn send_file(
        &self,
        send: &mut ByteSender,
        mut recv: ByteReceiver,
    ) -> Result<(), CopiedFileError> {
        let reading = read_message::<_, pb::CopiedFileRequest>(&mut recv, MAX_FILE_BYTES);
        let request = match tokio::time::timeout(SILENCE, reading).await {
            Ok(Ok(Some(request))) => request,
            _ => return Err(CopiedFileError::Stopped),
        };
        let given = self.may_read(&request).await?;
        let place = entry_place(request.entry).ok_or(CopiedFileError::Stopped)?;
        let size = given.files.list().file_size(place);
        let left = size.and_then(|size| size.checked_sub(request.start));
        let left = left.ok_or(CopiedFileError::Stopped)?;
        let mut in_paste = given.open.open_file(place, left);
        let sending = send_from(given.files.as_ref(), place, request.start, send, &in_paste);
        let sent = tokio::select! {
            biased;
            () = given.open.closed().cancelled() => Err(CopiedFileError::Stopped),
            sent = sending => sent,
        };
        match sent {
            // Programs often read only a part of a file.
            Ok(()) | Err(CopiedFileError::Stopped) => {}
            Err(error) => in_paste.failed(error),
        }
        sent
    }

    /// Only a list that was given in this session, and while files are allowed.
    async fn may_read(&self, request: &pb::CopiedFileRequest) -> Result<Given, CopiedFileError> {
        let find = |lists: &mut Vec<Given>| {
            let mut lists = lists.iter();
            lists
                .find(|given| given.open.copy() == request.copy)
                .cloned()
        };
        let given = self.lists_now(find).flatten();
        let given = given.ok_or(CopiedFileError::Stopped)?;
        if !self.session.sharing.is_on() {
            return Err(CopiedFileError::Stopped);
        }
        // Behind a lock screen nobody sees what leaves. A paste that is running goes on.
        if !given.open.is_pasting() && self.is_locked().await {
            return Err(CopiedFileError::Stopped);
        }
        Ok(given)
    }

    async fn is_locked(&self) -> bool {
        let clipboard = Arc::clone(&self.ports.clipboard);
        let locked = tokio::task::spawn_blocking(move || clipboard.is_locked()).await;
        locked.unwrap_or(false)
    }
}

async fn send_from(
    files: &dyn CopiedFiles,
    place: usize,
    start: u64,
    send: &mut ByteSender,
    in_paste: &FileInPaste,
) -> Result<(), CopiedFileError> {
    let mut reader = files.open(place, start).await?;
    let mut position = start;
    while let Some(piece) = reader.next().await? {
        let length = piece.len() as u64;
        in_paste.read(length)?;
        let writing = write_piece(send, PieceBody::Data(piece));
        match tokio::time::timeout(NOT_TAKEN, writing).await {
            Ok(Ok(())) => in_paste.arrived(position, length),
            // Nobody wants the rest there, or the connection is gone.
            _ => return Err(CopiedFileError::Stopped),
        }
        position += length;
    }
    Ok(())
}

async fn write_piece(send: &mut ByteSender, body: PieceBody) -> Result<(), SessionError> {
    let piece = pb::CopiedFilePiece { body: Some(body) };
    write_message(send, &piece, MAX_FILE_BYTES).await?;
    Ok(())
}

/// What the other side hears after something was copied here.
enum GivenList {
    Files {
        list: CopiedList,
        again: bool,
    },
    /// Perhaps with a reason that a person has to know.
    Nothing(Option<PasteProblem>),
}

/// Whether files are on the clipboard that were copied on this device.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilesHere {
    None,
    New,
    SameAsBefore,
}

/// Looks after the files on the clipboard of this device and gives them to the other one.
pub(crate) struct LocalCopies {
    giver: Arc<Giver>,
    /// The number that the clipboard gave to the files at the last look.
    last_look: Option<u64>,
    /// The number that the clipboard gave to the last copy we know.
    seen: Option<u64>,
    /// Whether files were shared at the last look. What is there when that begins is not given.
    was_shared: bool,
    has_given: bool,
    /// The lists that are being made or sent. Something newer stops them.
    sending: JoinSet<()>,
}

impl LocalCopies {
    pub(crate) fn new(giver: Arc<Giver>) -> Self {
        Self {
            giver,
            last_look: None,
            seen: None,
            was_shared: false,
            has_given: false,
            sending: JoinSet::new(),
        }
    }

    /// An error when nobody can tell now, because another program has the clipboard open.
    pub(crate) async fn look(&mut self) -> Result<FilesHere, SystemError> {
        if !self.giver.session.sharing.is_on() {
            self.stop_giving();
            return Ok(FilesHere::None);
        }
        let copied = self.giver.copied_here().await?;
        let last_look = std::mem::replace(&mut self.last_look, copied.as_ref().map(|now| now.copy));
        let files = match self.last_look {
            None => FilesHere::None,
            same if same == last_look => FilesHere::SameAsBefore,
            Some(_) => FilesHere::New,
        };
        if !self.was_shared {
            self.was_shared = true;
            self.giver.give_again.store(false, Ordering::Relaxed);
            self.seen = copied.as_ref().map(|copied| copied.copy);
            if let Some(copied) = &copied {
                self.giver
                    .do_not_give(copied.copy, PasteProblem::CopiedBefore);
            }
            return Ok(files);
        }
        let give_again = self.giver.give_again.swap(false, Ordering::Relaxed);
        let Some(copied) = copied else {
            // Something else is on the clipboard now.
            self.take_back();
            return Ok(files);
        };
        let in_use = *self.giver.in_use.borrow();
        if give_again && !in_use {
            // They are something new when the person comes back.
            self.seen = None;
        }
        if self.seen != Some(copied.copy) {
            self.take_back();
            if in_use {
                self.seen = Some(copied.copy);
                self.give(copied, false);
            }
        } else if give_again {
            self.giver.replace_lists();
            self.give(copied, true);
        }
        Ok(files)
    }

    /// Ends when it is worth to look again at once.
    pub(crate) async fn person_came(&self) {
        let mut in_use = self.giver.in_use.subscribe();
        let _ = in_use.changed().await;
    }

    fn give(&mut self, copied: CopiedHere, again: bool) {
        self.has_given = true;
        let copy = self.next_number();
        // Beside the news that the old files are gone: to look up the new ones can take a while.
        self.sending
            .spawn(Arc::clone(&self.giver).give(copy, copied, again));
    }

    fn take_back(&mut self) {
        if !std::mem::take(&mut self.has_given) {
            return;
        }
        self.giver.replace_lists();
        let copy = self.next_number();
        self.sending = JoinSet::new();
        let giver = Arc::clone(&self.giver);
        self.sending
            .spawn(async move { giver.send_list(copy, GivenList::Nothing(None)).await });
    }

    /// The other side does not know when the person here switches the clipboard off.
    pub(crate) fn stop_giving(&mut self) {
        self.was_shared = false;
        self.last_look = None;
        self.take_back();
    }

    fn next_number(&self) -> u64 {
        self.giver.copies.fetch_add(1, Ordering::Relaxed) + 1
    }
}
