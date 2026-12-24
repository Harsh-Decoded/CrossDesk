//! Reads files that were copied on the other device.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use cdrp_domain::copied_files::CopiedList;
use cdrp_protocol::convert::entry_number;
use cdrp_protocol::pb::copied_file_piece::Body as PieceBody;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio::time::Instant;

use super::SILENCE;
use super::paste::{FileInPaste, OpenList};
use crate::ports::{CopiedFileError, CopiedFileReader, CopiedFiles, PeerConnection};

const MAX_BYTES: usize = StreamKind::CopiedFile.max_message_bytes();
/// Pieces that may wait for the program that pastes.
const WAITING_PIECES: usize = 2;
/// After this long a file lets another one go first, if both slots are taken.
const TURN: Duration = Duration::from_secs(10);
/// A file that nobody reads for this long makes room for another one. Reading goes on later.
const PAUSE: Duration = Duration::from_secs(30);

pub(super) struct RemoteFiles {
    pub list: CopiedList,
    pub source: Source,
}

#[derive(Clone)]
pub(super) struct Source {
    pub connection: Arc<dyn PeerConnection>,
    pub open: OpenList,
    /// How many files may travel at the same time.
    pub slots: Arc<Semaphore>,
}

#[async_trait]
impl CopiedFiles for RemoteFiles {
    fn list(&self) -> &CopiedList {
        &self.list
    }

    async fn open(
        &self,
        place: usize,
        start: u64,
    ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
        let size = self.list.file_size(place);
        let left = size.and_then(|size| size.checked_sub(start));
        let left = left.ok_or(CopiedFileError::Unreadable)?;
        if self.source.open.closed().is_cancelled() {
            return Err(CopiedFileError::Stopped);
        }
        Ok(Box::new(RemoteFile {
            in_paste: self.source.open.open_file(place, left),
            source: self.source.clone(),
            entry: entry_number(place),
            position: start,
            left,
            pieces: None,
        }))
    }

    fn is_over(&self) -> bool {
        self.source.open.closed().is_cancelled()
    }
}

struct RemoteFile {
    source: Source,
    in_paste: FileInPaste,
    entry: u32,
    /// The place of the next byte.
    position: u64,
    left: u64,
    /// Empty before the first read, and after a pause.
    pieces: Option<mpsc::Receiver<Fetched>>,
}

/// The next bytes, or `None` after the last ones.
type Fetched = Result<Option<Vec<u8>>, CopiedFileError>;

#[async_trait]
impl CopiedFileReader for RemoteFile {
    async fn next(&mut self) -> Fetched {
        let closed = self.source.open.closed().clone();
        let next = tokio::select! {
            biased;
            () = closed.cancelled() => Err(CopiedFileError::Stopped),
            next = self.next_piece() => next,
        };
        if let Err(error) = next {
            self.in_paste.failed(error);
        }
        next
    }
}

impl RemoteFile {
    async fn next_piece(&mut self) -> Fetched {
        loop {
            let pieces = match &mut self.pieces {
                Some(pieces) => pieces,
                None => {
                    let pieces = self.fetch().await?;
                    self.pieces.insert(pieces)
                }
            };
            match pieces.recv().await {
                Some(Ok(Some(piece))) => {
                    let length = piece.len() as u64;
                    self.in_paste.read(length)?;
                    self.in_paste.arrived(self.position, length);
                    self.position += length;
                    self.left = self.left.saturating_sub(length);
                    return Ok(Some(piece));
                }
                Some(end) => return end,
                // It made room for another file.
                None => self.pieces = None,
            }
        }
    }

    /// Asks for the rest of the file.
    async fn fetch(&self) -> Result<mpsc::Receiver<Fetched>, CopiedFileError> {
        // The others give theirs back after a while, also when the other side says nothing.
        let slot = Arc::clone(&self.source.slots).acquire_owned().await;
        let slot = slot.map_err(|_| CopiedFileError::Stopped)?;
        let request = pb::CopiedFileRequest {
            copy: self.source.open.copy(),
            entry: self.entry,
            start: self.position,
        };
        let connection = Arc::clone(&self.source.connection);
        let (pieces, receiver) = mpsc::channel(WAITING_PIECES);
        let slots = Arc::clone(&self.source.slots);
        tokio::spawn(fetch(connection, request, self.left, pieces, slots, slot));
        Ok(receiver)
    }
}

/// Ends when the file is there, when nobody wants it any more, or for a pause.
async fn fetch(
    connection: Arc<dyn PeerConnection>,
    request: pb::CopiedFileRequest,
    length: u64,
    pieces: mpsc::Sender<Fetched>,
    slots: Arc<Semaphore>,
    slot: OwnedSemaphorePermit,
) {
    let turn = Instant::now() + TURN;
    let is_turn_over = || Instant::now() >= turn && slots.available_permits() == 0;
    let fetching = receive(connection.as_ref(), &request, length, &pieces, is_turn_over);
    let end = tokio::select! {
        () = pieces.closed() => return,
        end = fetching => end,
    };
    // Whoever pastes can take the rest at any time.
    drop(slot);
    match end {
        Ok(Progress::Complete { rest }) => {
            if !rest.is_empty() {
                let _ = pieces.send(Ok(Some(rest))).await;
            }
            let _ = pieces.send(Ok(None)).await;
        }
        Ok(Progress::Paused) => {}
        Err(error) => {
            let _ = pieces.send(Err(error)).await;
        }
    }
}

enum Progress {
    /// With the last bytes, which nobody has taken yet.
    Complete {
        rest: Vec<u8>,
    },
    Paused,
}

async fn receive(
    connection: &dyn PeerConnection,
    request: &pb::CopiedFileRequest,
    mut left: u64,
    pieces: &mpsc::Sender<Fetched>,
    is_turn_over: impl Fn() -> bool,
) -> Result<Progress, CopiedFileError> {
    let asking = async {
        let opening = connection.open_bidirectional(StreamKind::CopiedFile);
        let (mut send, recv) = opening.await.map_err(|_| CopiedFileError::Stopped)?;
        let asked = write_message(&mut send, request, MAX_BYTES).await;
        asked.map_err(|_| CopiedFileError::Stopped)?;
        let _ = send.shutdown().await;
        Ok(recv)
    };
    let mut recv = within_silence(asking).await?;
    // The last bytes are on their way already, and the other side takes the file for read. So
    // there is no pause any more.
    let may_be_sent = connection.unread_limit();
    let mut rest = Vec::new();
    loop {
        let reading = async {
            let piece = read_message::<_, pb::CopiedFilePiece>(&mut recv, MAX_BYTES).await;
            piece.map_err(|_| CopiedFileError::Stopped)
        };
        let piece = within_silence(reading).await?;
        // Without an end nobody knows whether something is missing.
        let piece = piece.ok_or(CopiedFileError::Stopped)?;
        match piece.body {
            Some(PieceBody::Data(data)) if !data.is_empty() => {
                // Longer than the list says.
                left = left
                    .checked_sub(data.len() as u64)
                    .ok_or(CopiedFileError::Changed)?;
                if left <= may_be_sent {
                    rest.extend(data);
                    continue;
                }
                let is_taken = pieces.send_timeout(Ok(Some(data)), PAUSE).await.is_ok();
                if !is_taken || is_turn_over() {
                    return Ok(Progress::Paused);
                }
            }
            Some(PieceBody::End(end)) => {
                return match pb::CopiedFileEnd::try_from(end) {
                    Ok(pb::CopiedFileEnd::Complete) if left == 0 => Ok(Progress::Complete { rest }),
                    Ok(pb::CopiedFileEnd::Complete | pb::CopiedFileEnd::Changed) => {
                        Err(CopiedFileError::Changed)
                    }
                    Ok(pb::CopiedFileEnd::Refused) => Err(CopiedFileError::Stopped),
                    _ => Err(CopiedFileError::Unreadable),
                };
            }
            _ => return Err(CopiedFileError::Unreadable),
        }
    }
}

async fn within_silence<T>(
    answer: impl Future<Output = Result<T, CopiedFileError>>,
) -> Result<T, CopiedFileError> {
    let answer = tokio::time::timeout(SILENCE, answer).await;
    answer.map_err(|_| CopiedFileError::Silent)?
}
