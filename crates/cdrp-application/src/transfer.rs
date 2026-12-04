//! File transfer over a dedicated stream. Used by both host and viewer (DRY).
//!
//! Sender: `FileOffer` -> (wait `FileOfferReply`) -> `FileMessage::Chunk`* ->
//! `FileMessage::End { sha256 }` -> (wait `FileResult`).

use std::sync::Arc;
use std::time::Duration;

use cdrp_domain::transfer::{SafeFileName, TransferDirection, TransferProgress};
use cdrp_domain::{SessionId, TransferId};
use cdrp_protocol::pb::file_message::Body as FileBody;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use crate::error::SessionError;
use crate::ports::{
    ByteReceiver, ByteSender, DownloadStore, IncomingFile, OutgoingFile, PeerConnection,
    TransferState, TransferUpdate,
};

const MAX_BYTES: usize = StreamKind::File.max_message_bytes();
const CHUNK_BYTES: usize = 256 * 1024;
const REPORT_EVERY_BYTES: u64 = 1024 * 1024;
const REPLY_TIMEOUT: Duration = Duration::from_secs(120);

pub(crate) type UpdateFn = Arc<dyn Fn(TransferUpdate) + Send + Sync>;

/// Who is moving a file and where progress is reported.
#[derive(Clone)]
pub(crate) struct TransferContext {
    pub session_id: SessionId,
    pub direction: TransferDirection,
    pub on_update: UpdateFn,
}

struct Report<'a> {
    context: &'a TransferContext,
    transfer_id: TransferId,
    file_name: String,
    bytes_total: u64,
}

impl Report<'_> {
    fn send(&self, bytes_done: u64, state: TransferState, detail: Option<String>) {
        (self.context.on_update)(TransferUpdate {
            session_id: self.context.session_id,
            transfer_id: self.transfer_id,
            file_name: self.file_name.clone(),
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
) -> Result<(), SessionError> {
    let transfer_id = TransferId::new();
    let report = Report {
        context,
        transfer_id,
        file_name: file.name.clone(),
        bytes_total: file.size,
    };
    report.send(0, TransferState::InProgress, None);

    let result = stream_file(connection, &mut file, transfer_id, &report).await;
    match &result {
        Ok(()) => report.send(file.size, TransferState::Completed, None),
        Err(error) => report.send(0, TransferState::Failed, Some(error.to_string())),
    }
    result
}

async fn stream_file(
    connection: &dyn PeerConnection,
    file: &mut OutgoingFile,
    transfer_id: TransferId,
    report: &Report<'_>,
) -> Result<(), SessionError> {
    let (mut send, mut recv) = connection.open_bidirectional(StreamKind::File).await?;
    let offer = pb::FileOffer {
        transfer_id: transfer_id.as_uuid().as_bytes().to_vec(),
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
        let message = pb::FileMessage {
            body: Some(FileBody::Chunk(pb::FileChunk {
                data: chunk.to_vec(),
            })),
        };
        write_message(&mut send, &message, MAX_BYTES).await?;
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
        Err(SessionError::Protocol("receiver rejected the file"))
    }
}

/// Handles a file stream opened by the peer.
pub(crate) async fn receive_file(
    mut send: ByteSender,
    mut recv: ByteReceiver,
    allowed: bool,
    downloads: &dyn DownloadStore,
    context: &TransferContext,
) -> Result<u64, SessionError> {
    let offer: pb::FileOffer = read_with_timeout(&mut recv, "file offer").await?;
    let transfer_id = Uuid::from_slice(&offer.transfer_id)
        .map(TransferId::from_uuid)
        .unwrap_or_default();

    let prepared = prepare_download(&offer, allowed, downloads).await;
    let (name, mut progress, mut target) = match prepared {
        Ok(ready) => ready,
        Err(reason) => {
            reject(&mut send, &reason).await;
            return Err(SessionError::NotPermitted);
        }
    };
    let report = Report {
        context,
        transfer_id,
        file_name: name.as_str().to_owned(),
        bytes_total: offer.size,
    };
    let reply = pb::FileOfferReply {
        accepted: true,
        reason: String::new(),
    };
    write_message(&mut send, &reply, MAX_BYTES).await?;
    report.send(0, TransferState::InProgress, None);

    let outcome = receive_body(&mut recv, &mut progress, target.as_mut(), &report).await;
    let result = match outcome {
        Ok(()) => target.commit().await.map_err(SessionError::from),
        Err(error) => {
            target.discard().await;
            Err(error)
        }
    };

    let file_result = pb::FileResult {
        ok: result.is_ok(),
        reason: result
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default(),
    };
    let _ = write_message(&mut send, &file_result, MAX_BYTES).await;
    let _ = send.shutdown().await;

    match result {
        Ok(path) => {
            report.send(progress.received(), TransferState::Completed, Some(path));
            Ok(progress.received())
        }
        Err(error) => {
            report.send(
                progress.received(),
                TransferState::Failed,
                Some(error.to_string()),
            );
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
    let _ = write_message(send, &reply, MAX_BYTES).await;
    let _ = send.shutdown().await;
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
        let message: pb::FileMessage = read_with_timeout(recv, "file data").await?;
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
        Ok(Ok(None)) => Err(SessionError::Protocol("file stream ended early")),
        Ok(Err(error)) => Err(error.into()),
    }
}
