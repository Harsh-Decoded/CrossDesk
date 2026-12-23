//! A changed program on the other side sends wrong lists and files, or asks for what it may not
//! have.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use cdrp_application::ports::{
    AuditEvent, ByteReceiver, CopiedFileError, CopiedFiles, IncomingStream, OutgoingFile,
    PeerConnection,
};
use cdrp_domain::copied_files::MAX_COPIED_ENTRIES;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{DeviceFingerprint, Permission, PermissionSet};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::pb::copied_file_piece::Body as Piece;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use support::clipboard::{file, folder, paste_file};
use support::pipes::{OneVisitor, PipeEnd, Talk, hello, pipe};
use support::*;
use tokio::io::AsyncReadExt;

const FILE_BYTES: usize = StreamKind::CopiedFile.max_message_bytes();
const LIST_BYTES: usize = StreamKind::CopiedFileList.max_message_bytes();

/// A visitor who may do everything, and does what the test says.
struct Visitor {
    connection: Arc<PipeEnd>,
    talk: Talk,
}

impl Visitor {
    async fn come(host: &Host) -> Self {
        Self::come_from(host, pb::Platform::Linux).await
    }

    /// Whether the host reads a list until its end.
    async fn sends(&self, parts: &[pb::CopiedFileList]) -> bool {
        let opening = self
            .connection
            .open_unidirectional(StreamKind::CopiedFileList);
        let mut send = opening.await.unwrap();
        for part in parts {
            if write_message(&mut send, part, LIST_BYTES).await.is_err() {
                return false;
            }
        }
        true
    }

    async fn come_from(host: &Host, platform: pb::Platform) -> Self {
        let (connection, host_end) = pipe(DeviceFingerprint::from_bytes([3; 32]));
        let service = host.service.clone();
        let door = Arc::new(OneVisitor::new(host_end));
        let closing = host.closing.clone();
        tokio::spawn(async move { service.serve_until(door, closing).await });
        let control = connection.open_bidirectional(StreamKind::Control).await;
        let (send, recv) = control.unwrap();
        let mut talk = Talk { send, recv };
        let Body::Hello(hello) = hello(pb::AuthMethod::Attended) else {
            unreachable!()
        };
        let copied_files = Some(pb::CopiedFilesSupport {
            gives: true,
            takes: true,
        });
        talk.say(Body::Hello(pb::Hello {
            copied_files,
            platform: platform.into(),
            ..hello
        }))
        .await;
        let started = loop {
            if let Body::SessionStarted(started) = talk.hear().await {
                break started;
            }
        };
        assert_eq!(started.copied_files, copied_files);
        Self { connection, talk }
    }

    /// What somebody copied at the host.
    async fn next_list(&self) -> pb::CopiedFileList {
        let stream = self.next(StreamKind::CopiedFileList).await;
        let IncomingStream::Unidirectional { mut recv, .. } = stream else {
            unreachable!()
        };
        let list = read_message::<_, pb::CopiedFileList>(&mut recv, LIST_BYTES).await;
        list.unwrap().unwrap()
    }

    /// Waits for a stream of this kind. The pictures come on others.
    async fn next(&self, wanted: StreamKind) -> IncomingStream {
        loop {
            let stream = self.connection.accept_stream().await.unwrap();
            let kind = match &stream {
                IncomingStream::Bidirectional { kind, .. }
                | IncomingStream::Unidirectional { kind, .. } => *kind,
            };
            if kind == wanted {
                return stream;
            }
        }
    }

    /// Asks for a file, and says how the answer ended and how much came before that.
    async fn ask_for(&self, copy: u64, entry: u32, start: u64) -> (Option<pb::CopiedFileEnd>, u64) {
        let opening = self.connection.open_bidirectional(StreamKind::CopiedFile);
        let (mut send, mut recv) = opening.await.unwrap();
        let request = pb::CopiedFileRequest { copy, entry, start };
        write_message(&mut send, &request, FILE_BYTES)
            .await
            .unwrap();
        let mut bytes = 0;
        loop {
            match next_piece(&mut recv).await {
                Some(Piece::Data(data)) => bytes += data.len() as u64,
                Some(Piece::End(end)) => return (Some(end.try_into().unwrap()), bytes),
                None => return (None, bytes),
            }
        }
    }

    /// Takes the next request for a file, and answers it with these pieces.
    async fn answer(&self, pieces: Vec<Piece>) {
        let stream = self.next(StreamKind::CopiedFile).await;
        let IncomingStream::Bidirectional {
            mut send, mut recv, ..
        } = stream
        else {
            unreachable!()
        };
        let request = read_message::<_, pb::CopiedFileRequest>(&mut recv, FILE_BYTES).await;
        assert_eq!(request.unwrap().unwrap().entry, 1);
        for body in pieces {
            let piece = pb::CopiedFilePiece { body: Some(body) };
            if write_message(&mut send, &piece, FILE_BYTES).await.is_err() {
                return;
            }
        }
    }
}

impl Visitor {
    async fn take_a_file(&self, ok: bool) {
        const BYTES: usize = StreamKind::File.max_message_bytes();
        let stream = self.next(StreamKind::File).await;
        let IncomingStream::Bidirectional {
            mut send, mut recv, ..
        } = stream
        else {
            unreachable!()
        };
        let offer = read_message::<_, pb::FileOffer>(&mut recv, BYTES).await;
        assert!(offer.unwrap().is_some());
        let yes = pb::FileOfferReply {
            accepted: true,
            reason: String::new(),
        };
        write_message(&mut send, &yes, BYTES).await.unwrap();
        loop {
            let message = read_message::<_, pb::FileMessage>(&mut recv, BYTES).await;
            if let Some(pb::file_message::Body::End(_)) = message.unwrap().unwrap().body {
                break;
            }
        }
        let result = pb::FileResult {
            ok,
            reason: String::new(),
        };
        write_message(&mut send, &result, BYTES).await.unwrap();
    }
}

async fn next_piece(recv: &mut ByteReceiver) -> Option<Piece> {
    let piece = read_message::<_, pb::CopiedFilePiece>(recv, FILE_BYTES).await;
    piece.unwrap()?.body
}

fn friendly_host() -> Host {
    let yes = cdrp_application::ports::ConsentDecision::Accept {
        permissions: PermissionSet::all(),
        trust_device: false,
    };
    start_host(|_| {}, yes)
}

fn entry(name: &str, size: u64) -> pb::CopiedEntry {
    pb::CopiedEntry {
        name: name.to_owned(),
        size,
        ..pb::CopiedEntry::default()
    }
}

fn list(copy: u64, entries: Vec<pb::CopiedEntry>) -> pb::CopiedFileList {
    pb::CopiedFileList {
        copy,
        entries,
        last: true,
        ..pb::CopiedFileList::default()
    }
}

async fn offered(host: &Host) -> Arc<dyn CopiedFiles> {
    eventually(|| host.clipboard.offered().is_some()).await;
    host.clipboard.offered().unwrap()
}

fn first_name(files: &Arc<dyn CopiedFiles>) -> &str {
    &files.list().entries().first().unwrap().name
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_with_paths_is_not_taken() {
    let host = friendly_host();
    let visitor = Visitor::come(&host).await;
    let mut copy = 0;
    for bad in ["../../.bashrc", "/etc/passwd", "a\\b", "..", ""] {
        copy += 1;
        visitor.sends(&[list(copy, vec![entry(bad, 1)])]).await;
    }
    let in_itself = pb::CopiedEntry {
        folder: 1,
        ..entry("a", 1)
    };
    visitor.sends(&[list(6, vec![in_itself])]).await;
    let endless = pb::CopiedFileList {
        last: false,
        ..list(7, vec![entry("a", 1); 1_000])
    };
    visitor
        .sends(&vec![endless; MAX_COPIED_ENTRIES / 1_000 + 2])
        .await;
    // Only this one is right, so it is the first one that arrives.
    visitor.sends(&[list(8, vec![entry("good", 1)])]).await;
    assert_eq!(first_name(&offered(&host).await), "good");
}

/// Otherwise somebody could fill the memory of the host, also without any right to do something.
#[tokio::test(flavor = "multi_thread")]
async fn a_list_is_not_read_when_it_cannot_be_right() {
    let host = friendly_host();
    let visitor = Visitor::come(&host).await;
    let part = |name: &str| pb::CopiedFileList {
        last: false,
        ..list(1, vec![entry(name, 1)])
    };
    assert!(visitor.sends(&vec![part("a.txt"); 3]).await);
    assert!(!visitor.sends(&vec![part(&"x".repeat(400_000)); 3]).await);

    let session = host.service.sessions().remove(0).session_id;
    let only_look = PermissionSet::empty().with(Permission::ViewScreen);
    assert!(host.service.set_session_permissions(&session, only_look));
    assert!(!visitor.sends(&vec![part("a.txt"); 3]).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_that_comes_too_late_is_not_taken() {
    let host = friendly_host();
    let mut visitor = Visitor::come(&host).await;
    let text = pb::ClipboardUpdate {
        text: "copied after the files".to_owned(),
        copy: 5,
    };
    visitor.talk.say(Body::Clipboard(text)).await;
    let text_there = || host.clipboard.text.lock().unwrap().is_some();
    eventually(text_there).await;
    visitor.sends(&[list(4, vec![entry("late", 1)])]).await;
    visitor.sends(&[list(6, vec![entry("newer", 1)])]).await;
    assert_eq!(first_name(&offered(&host).await), "newer");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_not_as_long_as_the_list_says_is_refused() {
    let host = friendly_host();
    let visitor = Visitor::come(&host).await;
    visitor.sends(&[list(1, vec![entry("a.txt", 100)])]).await;
    let files = offered(&host).await;
    let complete = Piece::End(pb::CopiedFileEnd::Complete.into());
    let answers = [
        (
            vec![Piece::Data(vec![1; 99]), complete.clone()],
            CopiedFileError::Changed,
        ),
        (
            vec![Piece::Data(vec![1; 101]), complete.clone()],
            CopiedFileError::Changed,
        ),
        // Nobody says that it is complete.
        (vec![Piece::Data(vec![1; 100])], CopiedFileError::Stopped),
        (vec![Piece::Data(Vec::new())], CopiedFileError::Unreadable),
        (vec![Piece::End(77)], CopiedFileError::Unreadable),
    ];
    for (pieces, expected) in answers {
        let ((), result) = tokio::join!(visitor.answer(pieces), paste_file(&files, 0));
        assert_eq!(result, Err(expected));
    }
    let right = vec![Piece::Data(vec![1; 60]), Piece::Data(vec![1; 40]), complete];
    let ((), result) = tokio::join!(visitor.answer(right), paste_file(&files, 0));
    assert_eq!(result.unwrap(), vec![1; 100]);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_files_of_the_list_can_be_read() {
    let host = friendly_host();
    let visitor = Visitor::come(&host).await;
    // What is there at the beginning is not given.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let copied = host
        .clipboard
        .copy_files(&[folder("Plans"), file("a.txt", 100).within(0)]);
    let list = visitor.next_list().await;
    assert!(list.last && list.entries.len() == 2);

    let refused = (Some(pb::CopiedFileEnd::Refused), 0);
    let copy = list.copy;
    // Another copy, no entry, a folder, none that exists, and a place behind the end.
    for (copy, entry, start) in [
        (copy + 1, 2, 0),
        (0, 2, 0),
        (copy, 0, 0),
        (copy, 1, 0),
        (copy, 3, 0),
        (copy, u32::MAX, 0),
        (copy, 2, 101),
        (copy, 2, u64::MAX),
    ] {
        assert_eq!(visitor.ask_for(copy, entry, start).await, refused);
    }
    assert_eq!(copied.opened(), 0);
    let complete = Some(pb::CopiedFileEnd::Complete);
    assert_eq!(visitor.ask_for(copy, 2, 0).await, (complete, 100));
    assert_eq!(visitor.ask_for(copy, 2, 40).await, (complete, 60));
    assert_eq!(visitor.ask_for(copy, 2, 100).await, (complete, 0));
}

fn logged(host: &Host) -> Vec<(TransferDirection, usize, u64)> {
    let events = host.audit.events.lock().unwrap();
    let moved = events.iter().filter_map(|event| match event {
        AuditEvent::FilesMoved {
            direction,
            files,
            bytes,
            ..
        } => Some((*direction, *files, *bytes)),
        _ => None,
    });
    moved.collect()
}

/// The visitor has every byte of the file by then, but hangs up before the message is over.
#[tokio::test(flavor = "multi_thread")]
async fn what_left_is_in_the_log_also_when_the_visitor_hangs_up() {
    let host = friendly_host();
    let visitor = Visitor::come(&host).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    host.clipboard.copy_files(&[file("contract.pdf", 1_000)]);
    let copy = visitor.next_list().await.copy;

    let opening = visitor
        .connection
        .open_bidirectional(StreamKind::CopiedFile);
    let (mut send, mut recv) = opening.await.unwrap();
    let request = pb::CopiedFileRequest {
        copy,
        entry: 1,
        start: 0,
    };
    write_message(&mut send, &request, FILE_BYTES)
        .await
        .unwrap();
    recv.read_exact(&mut [0; 1_000]).await.unwrap();
    drop((send, recv));
    visitor.connection.lose();
    eventually(|| logged(&host) == [(TransferDirection::Download, 1, 1_000)]).await;
}

/// The same with "Send a file": the visitor takes everything and says that it did not work.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_was_sent_is_in_the_log_whatever_the_visitor_says() {
    for ok in [true, false] {
        let host = friendly_host();
        let visitor = Visitor::come(&host).await;
        let session_id = host.service.sessions().remove(0).session_id;
        let contract = OutgoingFile {
            name: "contract.pdf".to_owned(),
            size: 1_000,
            reader: Box::new(std::io::Cursor::new(vec![7; 1_000])),
        };
        let sending = host.service.send_file(&session_id, contract);
        let (sent, ()) = tokio::join!(sending, visitor.take_a_file(ok));
        assert_eq!(sent.is_ok(), ok);
        assert_eq!(logged(&host), [(TransferDirection::Download, 1, 1_000)]);
    }
}

/// Windows has no room for such a path. It would leave the file out without a word.
#[tokio::test(flavor = "multi_thread")]
async fn paths_that_are_too_long_for_windows_are_told_and_not_given() {
    for (platform, why) in [
        (pb::Platform::Linux, pb::NotGiven::Unspecified),
        (pb::Platform::Windows, pb::NotGiven::PathTooLong),
    ] {
        let host = friendly_host();
        let visitor = Visitor::come_from(&host, platform).await;
        tokio::time::sleep(Duration::from_millis(600)).await;
        let long = "x".repeat(200);
        host.clipboard
            .copy_files(&[folder(&long), file(&long, 5).within(0)]);
        let list = visitor.next_list().await;
        assert_eq!(list.not_given(), why);
        assert_eq!(list.entries.is_empty(), why != pb::NotGiven::Unspecified);
    }
}
