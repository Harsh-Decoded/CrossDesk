//! File transfer over a dedicated stream. Used by both host and viewer (DRY).
//!
//! Sender: `FileOffer` -> (wait `FileOfferReply`) -> `FileMessage::Chunk`* ->
//! `FileMessage::End { sha256 }` -> (wait `FileResult`).
//!
//! Either side can stop. A sender that stops ends its stream early. A receiver that stops sends
//! its `FileResult` early. Both ways an older version sees a failed transfer. A file also stops when
//! the right to exchange files is taken away.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_domain::names::readable;
use cdrp_domain::transfer::{SafeFileName, TransferDirection, TransferProgress};
use cdrp_domain::{Permission, PermissionSet, SessionId, TransferId};
use cdrp_protocol::pb::file_message::Body as FileBody;
use cdrp_protocol::{FrameError, StreamKind, pb, read_message, write_message};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use crate::error::SessionError;
use crate::ports::{
    ByteReceiver, ByteSender, DownloadStore, IncomingFile, OutgoingFile, PeerConnection,
    TransferState, TransferUpdate,
};

const MAX_BYTES: usize = StreamKind::File.max_message_bytes();
const CHUNK_BYTES: usize = 256 * 1024;
const REPORT_EVERY_BYTES: u64 = 1024 * 1024;
const REPLY_TIMEOUT: Duration = Duration::from_secs(120);
/// How long to tell the other side why a file is over, and to look for its reason.
const REASON_TIMEOUT: Duration = Duration::from_secs(2);
/// `FileResult::reason` of a receiver that stopped.
const STOPPED: &str = "stopped";

pub(crate) type UpdateFn = Arc<dyn Fn(TransferUpdate) + Send + Sync>;

/// Files that are moving right now, so that a person can stop one of them.
#[derive(Default)]
pub(crate) struct RunningTransfers {
    running: Mutex<HashMap<TransferId, CancellationToken>>,
}

impl RunningTransfers {
    /// Returns `false` if the transfer is already over.
    pub(crate) fn stop(&self, id: &TransferId) -> bool {
        let running = self.running.lock().ok();
        let token = running.and_then(|running| running.get(id).cloned());
        token.inspect(CancellationToken::cancel).is_some()
    }

    pub(crate) fn add(&self, id: TransferId) -> CancellationToken {
        let token = CancellationToken::new();
        if let Ok(mut running) = self.running.lock() {
            running.insert(id, token.clone());
        }
        token
    }

    pub(crate) fn remove(&self, id: &TransferId) {
        if let Ok(mut running) = self.running.lock() {
            running.remove(id);
        }
    }
}

/// Who is moving a file and where progress is reported.
#[derive(Clone)]
pub(crate) struct TransferContext {
    pub session_id: SessionId,
    pub direction: TransferDirection,
    pub permissions: watch::Receiver<PermissionSet>,
    pub running: Arc<RunningTransfers>,
    pub on_update: UpdateFn,
}

impl TransferContext {
    fn is_allowed(&self) -> bool {
        self.permissions.borrow().allows(Permission::FileTransfer)
    }

    /// Ends when files are not allowed any more.
    async fn forbidden(&self) {
        let mut permissions = self.permissions.clone();
        // An error means that the session is over, and with it every right.
        let _ = permissions
            .wait_for(|now| !now.allows(Permission::FileTransfer))
            .await;
    }
}

/// One transfer in the list of running ones. It leaves the list when this value is dropped, also
/// when the session ends in the middle. Drop it before the last report: whoever reads there that a
/// file is over must not be able to stop it any more.
struct Running<'a> {
    context: &'a TransferContext,
    id: TransferId,
    stop: CancellationToken,
}

impl<'a> Running<'a> {
    fn new(context: &'a TransferContext) -> Self {
        let id = TransferId::new();
        Self {
            context,
            id,
            stop: context.running.add(id),
        }
    }

    /// Does the work until it is done, a person stops it, or files are not allowed any more.
    async fn unless_stopped<T>(
        &self,
        work: impl Future<Output = Result<T, SessionError>>,
    ) -> Result<T, SessionError> {
        tokio::select! {
            biased;
            () = self.stop.cancelled() => Err(SessionError::TransferStopped),
            () = self.context.forbidden() => Err(SessionError::TransferStopped),
            result = work => result,
        }
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.context.running.remove(&self.id);
    }
}

/// How a file went out.
pub(crate) struct Sent {
    /// What left this device, also when something went wrong later.
    pub bytes: u64,
    pub result: Result<(), SessionError>,
}

struct Report<'a> {
    context: &'a TransferContext,
    transfer_id: TransferId,
    file_name: String,
    bytes_total: u64,
}

impl Report<'_> {
    fn send_end(&self, bytes_done: u64, error: &SessionError) {
        let state = match error {
            SessionError::TransferStopped => TransferState::Stopped,
            _ => TransferState::Failed,
        };
        self.send(bytes_done, state, Some(error.to_string()));
    }

    fn send(&self, bytes_done: u64, state: TransferState, detail: Option<String>) {
        (self.context.on_update)(TransferUpdate {
            session_id: self.context.session_id,
            transfer_id: self.transfer_id,
            file_name: self.file_name.clone(),
            pasted_with: None,
            copied_here: None,
            direction: self.context.direction,
            bytes_done,
            bytes_total: self.bytes_total,
            state,
            detail,
        });
    }
}

pub(crate) async fn send_file(
    connection: &dyn PeerConnection,
    mut file: OutgoingFile,
    context: &TransferContext,
) -> Sent {
    if !context.is_allowed() {
        return Sent {
            bytes: 0,
            result: Err(SessionError::NotPermitted),
        };
    }
    let running = Running::new(context);
    let report = Report {
        context,
        transfer_id: running.id,
        file_name: readable(&file.name),
        bytes_total: file.size,
    };
    report.send(0, TransferState::InProgress, None);

    let left = AtomicU64::new(0);
    let sending = stream_file(connection, &mut file, &report, &left);
    let result = running.unless_stopped(sending).await;
    drop(running);
    match &result {
        Ok(()) => report.send(file.size, TransferState::Completed, None),
        Err(error) => report.send_end(0, error),
    }
    Sent {
        bytes: left.into_inner(),
        result,
    }
}

async fn stream_file(
    connection: &dyn PeerConnection,
    file: &mut OutgoingFile,
    report: &Report<'_>,
    left: &AtomicU64,
) -> Result<(), SessionError> {
    let (mut send, mut recv) = connection.open_bidirectional(StreamKind::File).await?;
    let offer = pb::FileOffer {
        transfer_id: report.transfer_id.as_uuid().as_bytes().to_vec(),
        file_name: file.name.clone(),
        size: file.size,
    };
    write_message(&mut send, &offer, MAX_BYTES).await?;

    let reply: pb::FileOfferReply = read_with_timeout(&mut recv, "file offer reply").await?;
    if !reply.accepted {
        return Err(SessionError::NotPermitted);
    }

    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK_BYTES];
    let mut sent: u64 = 0;
    let mut last_report: u64 = 0;
    loop {
        let read = file
            .reader
            .read(&mut buffer)
            .await
            .map_err(cdrp_protocol::FrameError::Io)?;
        let Some(chunk) = buffer.get(..read).filter(|chunk| !chunk.is_empty()) else {
            break;
        };
        hasher.update(chunk);
        sent += read as u64;
        if sent > file.size {
            return Err(SessionError::Protocol("file grew while sending"));
        }
        // Before it leaves: the other side does not have to say that it arrived.
        left.store(sent, Ordering::Relaxed);
        let message = pb::FileMessage {
            body: Some(FileBody::Chunk(pb::FileChunk {
                data: chunk.to_vec(),
            })),
        };
        if let Err(error) = write_message(&mut send, &message, MAX_BYTES).await {
            return Err(why_refused(&mut recv, error).await);
        }
        if sent - last_report >= REPORT_EVERY_BYTES {
            last_report = sent;
            report.send(sent, TransferState::InProgress, None);
        }
    }

    let end = pb::FileMessage {
        body: Some(FileBody::End(pb::FileEnd {
            sha256: hasher.finalize().to_vec(),
        })),
    };
    write_message(&mut send, &end, MAX_BYTES).await?;
    let _ = send.shutdown().await;

    let result: pb::FileResult = read_with_timeout(&mut recv, "file result").await?;
    if result.ok && sent == file.size {
        Ok(())
    } else {
        Err(rejection(&result))
    }
}

/// The receiver no longer takes data. It may have said why.
async fn why_refused(recv: &mut ByteReceiver, error: FrameError) -> SessionError {
    let reason = read_message::<_, pb::FileResult>(recv, MAX_BYTES);
    match tokio::time::timeout(REASON_TIMEOUT, reason).await {
        Ok(Ok(Some(result))) => rejection(&result),
        _ => error.into(),
    }
}

fn rejection(result: &pb::FileResult) -> SessionError {
    if result.reason == STOPPED {
        SessionError::TransferStopped
    } else {
        SessionError::Protocol("receiver rejected the file")
    }
}

/// Handles a file stream opened by the peer.
pub(crate) async fn receive_file(
    mut send: ByteSender,
    mut recv: ByteReceiver,
    downloads: &dyn DownloadStore,
    context: &TransferContext,
) -> Result<u64, SessionError> {
    let offer: pb::FileOffer = read_with_timeout(&mut recv, "file offer").await?;
    let prepared = prepare_download(&offer, context.is_allowed(), downloads).await;
    let (name, mut progress, mut target) = match prepared {
        Ok(ready) => ready,
        Err(reason) => {
            reject(&mut send, &reason).await;
            return Err(SessionError::NotPermitted);
        }
    };
    // The sender's ID is not used: two files with the same one could not be told apart.
    let running = Running::new(context);
    let report = Report {
        context,
        transfer_id: running.id,
        file_name: name.as_str().to_owned(),
        bytes_total: offer.size,
    };
    let reply = pb::FileOfferReply {
        accepted: true,
        reason: String::new(),
    };
    write_message(&mut send, &reply, MAX_BYTES).await?;
    report.send(0, TransferState::InProgress, None);

    let receiving = receive_body(&mut recv, &mut progress, target.as_mut(), &report);
    let outcome = running.unless_stopped(receiving).await;
    drop(running);
    let result = match outcome {
        Ok(()) => target.commit().await.map_err(SessionError::from),
        Err(error) => {
            // Removes the half file. Whoever reads below that it was stopped must not find it.
            drop(target);
            Err(error)
        }
    };

    let file_result = pb::FileResult {
        ok: result.is_ok(),
        reason: match &result {
            Ok(_) => String::new(),
            Err(SessionError::TransferStopped) => STOPPED.to_owned(),
            Err(error) => error.to_string(),
        },
    };
    tell_last(&mut send, &file_result).await;

    match result {
        Ok(path) => {
            report.send(progress.received(), TransferState::Completed, Some(path));
            Ok(progress.received())
        }
        Err(error) => {
            report.send_end(progress.received(), &error);
            Err(error)
        }
    }
}

async fn prepare_download(
    offer: &pb::FileOffer,
    allowed: bool,
    downloads: &dyn DownloadStore,
) -> Result<(SafeFileName, TransferProgress, Box<dyn IncomingFile>), String> {
    if !allowed {
        return Err("file transfer is not permitted".to_owned());
    }
    let name = SafeFileName::sanitize(&offer.file_name).map_err(|e| e.to_string())?;
    let progress = TransferProgress::new(offer.size).map_err(|e| e.to_string())?;
    let target = downloads.begin(&name).await.map_err(|e| e.to_string())?;
    Ok((name, progress, target))
}

async fn reject(send: &mut ByteSender, reason: &str) {
    let reply = pb::FileOfferReply {
        accepted: false,
        reason: reason.to_owned(),
    };
    tell_last(send, &reply).await;
}

/// The last message of a receiver. The file is over here, also when the sender does not listen.
async fn tell_last(send: &mut ByteSender, message: &impl prost::Message) {
    let telling = async {
        let _ = write_message(send, message, MAX_BYTES).await;
        let _ = send.shutdown().await;
    };
    let _ = tokio::time::timeout(REASON_TIMEOUT, telling).await;
}

async fn receive_body(
    recv: &mut ByteReceiver,
    progress: &mut TransferProgress,
    target: &mut dyn IncomingFile,
    report: &Report<'_>,
) -> Result<(), SessionError> {
    let mut hasher = Sha256::new();
    let mut last_report: u64 = 0;
    loop {
        let message = match read_with_timeout::<pb::FileMessage>(recv, "file data").await {
            // The sender ended its stream before the end of the file: someone stopped it there.
            Err(SessionError::Frame(FrameError::Truncated) | SessionError::StreamEnded) => {
                return Err(SessionError::TransferStopped);
            }
            other => other?,
        };
        match message.body {
            Some(FileBody::Chunk(chunk)) => {
                progress
                    .add(chunk.data.len())
                    .map_err(|_| SessionError::Protocol("file larger than announced"))?;
                hasher.update(&chunk.data);
                target.write(&chunk.data).await?;
                if progress.received() - last_report >= REPORT_EVERY_BYTES {
                    last_report = progress.received();
                    report.send(last_report, TransferState::InProgress, None);
                }
            }
            Some(FileBody::End(end)) => {
                progress
                    .finish()
                    .map_err(|_| SessionError::Protocol("file shorter than announced"))?;
                let digest = hasher.finalize();
                return if digest.as_slice() == end.sha256.as_slice() {
                    Ok(())
                } else {
                    Err(SessionError::Protocol("file checksum mismatch"))
                };
            }
            None => return Err(SessionError::Protocol("empty file message")),
        }
    }
}

async fn read_with_timeout<M: prost::Message + Default>(
    recv: &mut ByteReceiver,
    what: &'static str,
) -> Result<M, SessionError> {
    match tokio::time::timeout(REPLY_TIMEOUT, read_message::<_, M>(recv, MAX_BYTES)).await {
        Err(_) => Err(SessionError::Timeout(what)),
        Ok(Ok(Some(message))) => Ok(message),
        Ok(Ok(None)) => Err(SessionError::StreamEnded),
        Ok(Err(error)) => Err(error.into()),
    }
}
