//! Files that somebody copies on one device and pastes on the other, between two real sessions.
//!
//! The time of these tests runs faster than the real one: see [`run_faster`].
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use cdrp_application::copied_files::OpenFile;
use cdrp_application::host::HostPolicy;
use cdrp_application::ports::{
    AuditEvent, ConsentDecision, CopiedFileError, CopiedFiles, FileClipboardPort, HostEvent,
    PasteProblem, TransferState, TransferUpdate, ViewerEvent,
};
use cdrp_application::viewer::{ViewerCredentials, ViewerSession};
use cdrp_domain::copied_files::MAX_COPIED_ENTRIES;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{DeviceFingerprint, InputEvent, KeyCode, Permission, PermissionSet, SessionId};
use support::clipboard::{FakeFile, MemoryClipboard, MemoryFiles, file, folder, paste, paste_file};
use support::pipes::{OneHost, OneVisitor, PipeEnd, pipe};
use support::*;
use tokio::time::Instant;

/// Long enough for several looks at the clipboard.
const A_WHILE: Duration = Duration::from_secs(2);
/// So long a paste waits for the other side, or stays open without a read.
const SILENCE: Duration = Duration::from_secs(30);

/// Where the files are copied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum From {
    Viewer,
    Host,
}
const BOTH: [From; 2] = [From::Viewer, From::Host];

struct Devices {
    host: Host,
    viewer: Viewer,
    session: ViewerSession,
    session_id: SessionId,
    out: Outputs,
    wire: Arc<PipeEnd>,
}

struct Setup {
    /// Not every computer can.
    host_can: bool,
    viewer_can: bool,
    viewer_is_phone: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            host_can: true,
            viewer_can: true,
            viewer_is_phone: false,
        }
    }
}

fn accept() -> ConsentDecision {
    ConsentDecision::Accept {
        permissions: PermissionSet::all(),
        trust_device: false,
    }
}

/// Without sound, because its threads do not know the pretended time of these tests.
fn computer(can: bool) -> Equipment {
    let mut equipment = Equipment {
        has_sound: false,
        ..Equipment::default()
    };
    if !can {
        equipment.copied_files = None;
    }
    equipment
}

fn phone() -> Equipment {
    let equipment = computer(true);
    equipment.clipboard.is_phone.store(true, Ordering::SeqCst);
    equipment
}

/// Lets a visitor in at the host. They talk through a pipe in this program.
async fn visit(
    host: &Host,
    number: u8,
    equipment: Equipment,
) -> (Viewer, ViewerSession, Outputs, Arc<PipeEnd>) {
    let fingerprint = DeviceFingerprint::from_bytes([number; 32]);
    let (viewer_end, host_end) = pipe(fingerprint);
    let service = host.service.clone();
    let door = Arc::new(OneVisitor::new(host_end));
    let closing = host.closing.clone();
    tokio::spawn(async move { service.serve_until(door, closing).await });
    let dialer = Arc::new(OneHost(viewer_end.clone()));
    let viewer = new_viewer_with(dialer, fingerprint, equipment);
    let request = request(host.address, ViewerCredentials::Attended);
    let (session, out) = connect(&viewer, request).await;
    (viewer, session.unwrap(), out, viewer_end)
}

async fn devices(setup: Setup) -> Devices {
    run_faster();
    let host = start_host_with(
        FakeVideo::default(),
        computer(setup.host_can),
        |_| {},
        accept(),
    );
    let equipment = if setup.viewer_is_phone {
        phone()
    } else {
        computer(setup.viewer_can)
    };
    let (viewer, session, out, wire) = visit(&host, 3, equipment).await;
    session.set_in_use(true);
    // What is on the clipboard at the beginning is not shared.
    a_while().await;
    Devices {
        session_id: session.session_id(),
        host,
        viewer,
        session,
        out,
        wire,
    }
}

/// About ten times as fast. The time cannot jump, because the pretend screen is always busy.
fn run_faster() {
    let tick = || std::thread::sleep(Duration::from_millis(1));
    tokio::spawn(async move {
        while tokio::task::spawn_blocking(tick).await.is_ok() {
            tokio::time::advance(Duration::from_millis(10)).await;
        }
    });
}

async fn a_while() {
    tokio::time::sleep(A_WHILE).await;
}

fn three_files_and_a_folder() -> Vec<FakeFile> {
    vec![
        folder("Plans"),
        file("floor.pdf", 7_500).within(0),
        folder("Old").within(0),
        file("Größe & Bericht #1 50%.txt", 2_000).within(2),
        file("empty.txt", 0),
        file("contract.pdf", 1_000),
    ]
}

/// Why nothing happens after Ctrl+V in the picture, as the person there is told.
async fn told_after_ctrl_v(session: &ViewerSession, out: &mut Outputs) -> Option<PasteProblem> {
    while out.events.try_recv().is_ok() {}
    for (code, pressed) in [(29, true), (47, true), (47, false), (29, false)] {
        let code = KeyCode::new(code).unwrap();
        session.send_input(InputEvent::Key { code, pressed });
    }
    a_while().await;
    let told = std::iter::from_fn(|| out.events.try_recv().ok());
    let mut problems = told.filter_map(|event| match event {
        ViewerEvent::PasteProblem(problem) => Some(problem),
        _ => None,
    });
    let first = problems.next();
    assert!(problems.next().is_none(), "once is enough");
    first
}

impl Devices {
    async fn told_after_ctrl_v(&mut self) -> Option<PasteProblem> {
        told_after_ctrl_v(&self.session, &mut self.out).await
    }

    fn clipboard_at(&self, side: From) -> &Arc<MemoryClipboard> {
        match side {
            From::Viewer => &self.viewer.clipboard,
            From::Host => &self.host.clipboard,
        }
    }

    fn copy(&self, from: From, files: &[FakeFile]) -> Arc<MemoryFiles> {
        self.clipboard_at(from).copy_files(files)
    }

    /// What Ctrl+V would paste on the other side.
    fn there(&self, from: From) -> Option<Arc<dyn CopiedFiles>> {
        match from {
            From::Viewer => self.host.clipboard.offered(),
            From::Host => self.viewer.clipboard.offered(),
        }
    }

    async fn arrived(&self, from: From) -> Arc<dyn CopiedFiles> {
        eventually(|| self.there(from).is_some()).await;
        self.there(from).unwrap()
    }

    async fn gone(&self, from: From) {
        eventually(|| self.there(from).is_none()).await;
    }

    async fn copy_and_wait(&self, from: From, files: &[FakeFile]) -> Arc<dyn CopiedFiles> {
        let before = self.there(from);
        self.copy(from, files);
        let is_new = |now: &Arc<dyn CopiedFiles>| {
            before
                .as_ref()
                .is_none_or(|before| !Arc::ptr_eq(before, now))
        };
        eventually(|| self.there(from).as_ref().is_some_and(is_new)).await;
        self.there(from).unwrap()
    }

    /// The next news of a paste in this state, at the host and at the viewer.
    async fn lines(&mut self, state: TransferState) -> (TransferUpdate, TransferUpdate) {
        let is_it = |update: &TransferUpdate| update.state == state;
        let at_host = wait_for(
            &mut self.host.events,
            |event| matches!(event, HostEvent::Transfer(update) if is_it(update)),
        );
        let HostEvent::Transfer(at_host) = at_host.await else {
            unreachable!()
        };
        let at_viewer = wait_for(
            &mut self.out.events,
            |event| matches!(event, ViewerEvent::Transfer(update) if is_it(update)),
        );
        let ViewerEvent::Transfer(at_viewer) = at_viewer.await else {
            unreachable!()
        };
        (at_host, at_viewer)
    }

    /// Everything that was told on both sides until now.
    fn all_lines(&mut self) -> Vec<TransferUpdate> {
        let mut lines = Vec::new();
        while let Ok(event) = self.host.events.try_recv() {
            if let HostEvent::Transfer(update) = event {
                lines.push(update);
            }
        }
        while let Ok(event) = self.out.events.try_recv() {
            if let ViewerEvent::Transfer(update) = event {
                lines.push(update);
            }
        }
        lines
    }

    fn logged(&self) -> Vec<(TransferDirection, usize, u64)> {
        let events = self.host.audit.events.lock().unwrap();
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

    fn allow(&self, permissions: PermissionSet) {
        let host = &self.host.service;
        assert!(host.set_session_permissions(&self.session_id, permissions));
    }
}

fn direction(from: From) -> TransferDirection {
    match from {
        From::Viewer => TransferDirection::Upload,
        From::Host => TransferDirection::Download,
    }
}

// ---------- it works ----------

#[tokio::test(start_paused = true)]
async fn files_and_folders_can_be_pasted_on_the_other_side() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let copied = devices.copy(from, &three_files_and_a_folder());
        let there = devices.arrived(from).await;
        assert_eq!(there.list(), copied.list(), "{from:?}");

        let contents = paste(&there).await.unwrap();
        for (place, content) in contents.iter().enumerate() {
            if copied.list().file_size(place).is_some() {
                assert_eq!(*content, copied.contents(place));
            }
        }

        let (at_host, at_viewer) = devices.lines(TransferState::Completed).await;
        for line in [at_host, at_viewer] {
            assert_eq!(
                (line.file_name.as_str(), line.pasted_with),
                ("Plans", Some(2))
            );
            assert_eq!((line.bytes_done, line.bytes_total), (10_500, 10_500));
            assert_eq!(line.direction, direction(from));
        }
        eventually(|| devices.logged() == [(direction(from), 4, 10_500)]).await;
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_read_before_somebody_pastes() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let copied = devices.copy(from, &three_files_and_a_folder());
        devices.arrived(from).await;
        a_while().await;
        assert_eq!(copied.opened(), 0);
        assert!(devices.all_lines().is_empty() && devices.logged().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn the_same_files_can_be_pasted_twice() {
    let devices = devices(Setup::default()).await;
    let there = devices
        .copy_and_wait(From::Viewer, &[file("a.txt", 5_000)])
        .await;
    for _ in 0..2 {
        assert_eq!(paste(&there).await.unwrap()[0].len(), 5_000);
        a_while().await;
    }
    let one = (TransferDirection::Upload, 1, 5_000);
    assert_eq!(devices.logged(), [one, one]);
}

/// A file manager reads a little of a file first, to show what kind it is, and opens files again.
#[tokio::test(start_paused = true)]
async fn one_paste_has_one_line_however_it_is_read() {
    let mut devices = devices(Setup::default()).await;
    let files = [file("a.txt", 9_000), file("b.txt", 9_000)];
    let there = devices.copy_and_wait(From::Host, &files).await;
    let read = |place, start, length| {
        let mut file = OpenFile::new(there.clone(), place).unwrap();
        async move { file.read(start, length).await.unwrap() }
    };
    assert_eq!(read(0, 0, 100).await.len(), 100);
    assert_eq!(read(1, 4_000, 100).await.len(), 100);
    paste(&there).await.unwrap();
    let (at_host, at_viewer) = devices.lines(TransferState::Completed).await;
    a_while().await;
    assert!(devices.all_lines().is_empty());
    assert_eq!(at_host.pasted_with, Some(1));
    assert_eq!(at_viewer.bytes_done, 18_000);
    assert_eq!(devices.logged(), [(TransferDirection::Download, 2, 18_000)]);
}

/// Nobody tells when a file manager is done.
#[tokio::test(start_paused = true)]
async fn a_paste_of_some_of_the_files_ends_by_itself() {
    let mut devices = devices(Setup::default()).await;
    let files = [file("a.txt", 3_000), file("b.txt", 9_000)];
    let there = devices.copy_and_wait(From::Host, &files).await;
    paste_file(&there, 0).await.unwrap();
    tokio::time::sleep(SILENCE).await;
    let (at_host, at_viewer) = devices.lines(TransferState::Completed).await;
    assert_eq!((at_host.bytes_done, at_viewer.bytes_done), (3_000, 3_000));
    assert_eq!(devices.logged(), [(TransferDirection::Download, 1, 3_000)]);
    // They are still on the clipboard.
    paste_file(&devices.there(From::Host).unwrap(), 1)
        .await
        .unwrap();
}

#[tokio::test(start_paused = true)]
async fn several_files_can_be_read_at_the_same_time() {
    let devices = devices(Setup::default()).await;
    let files: Vec<_> = (0..5).map(|n| file(&format!("{n}.bin"), 20_000)).collect();
    let copied = devices.copy(From::Viewer, &files);
    let there = devices.arrived(From::Viewer).await;
    let (a, b, c, d, e) = tokio::join!(
        paste_file(&there, 0),
        paste_file(&there, 1),
        paste_file(&there, 2),
        paste_file(&there, 3),
        paste_file(&there, 4),
    );
    for (place, content) in [a, b, c, d, e].into_iter().enumerate() {
        assert_eq!(content.unwrap(), copied.contents(place));
    }
}

/// More would leave less room for the picture and the mouse.
#[tokio::test(start_paused = true)]
async fn two_files_travel_at_the_same_time() {
    let devices = devices(Setup::default()).await;
    let files: Vec<_> = (0..3)
        .map(|n| file(&format!("{n}.bin"), 90_000).silent_from(0))
        .collect();
    let copied = devices.copy(From::Viewer, &files);
    let there = devices.arrived(From::Viewer).await;
    for place in 0..3 {
        let there = there.clone();
        tokio::spawn(async move { paste_file(&there, place).await });
    }
    a_while().await;
    assert_eq!(copied.opened(), 2);
}

/// Two long films must not hold up a letter.
#[tokio::test(start_paused = true)]
async fn a_third_file_gets_its_turn() {
    let devices = devices(Setup::default()).await;
    let files: Vec<_> = (0..3).map(|n| file(&format!("{n}.bin"), 90_000)).collect();
    let copied = devices.copy(From::Viewer, &files);
    let there = devices.arrived(From::Viewer).await;
    let mut long_ones = Vec::new();
    for place in 0..2 {
        let mut file = OpenFile::new(there.clone(), place).unwrap();
        file.read(0, 1_000).await.unwrap();
        long_ones.push(file);
    }
    let third = tokio::spawn(async move { paste_file(&there, 2).await });
    for second in 1..=40 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        for (place, file) in long_ones.iter_mut().enumerate() {
            let piece = file.read(second * 1_000, 1_000).await.unwrap();
            assert!(copied.contents(place)[second as usize * 1_000..].starts_with(&piece));
        }
    }
    assert!(third.is_finished());
    assert_eq!(third.await.unwrap().unwrap(), copied.contents(2));
}

/// Somebody opens a pasted video in a player and lets it stand still.
#[tokio::test(start_paused = true)]
async fn a_file_that_nobody_reads_on_makes_room_for_others_and_goes_on_later() {
    let devices = devices(Setup::default()).await;
    let files: Vec<_> = (0..3).map(|n| file(&format!("{n}.bin"), 90_000)).collect();
    let copied = devices.copy(From::Viewer, &files);
    let there = devices.arrived(From::Viewer).await;
    let mut slow = Vec::new();
    for place in 0..2 {
        let mut file = OpenFile::new(there.clone(), place).unwrap();
        file.read(0, 1_000).await.unwrap();
        slow.push(file);
    }
    tokio::time::sleep(SILENCE * 2).await;
    assert_eq!(paste_file(&there, 2).await.unwrap(), copied.contents(2));
    for (place, file) in slow.iter_mut().enumerate() {
        let rest = file.read(1_000, 89_000).await.unwrap();
        assert_eq!(rest, copied.contents(place)[1_000..]);
    }
}

// ---------- when files are given ----------

#[tokio::test(start_paused = true)]
async fn files_from_before_the_visit_are_not_given() {
    run_faster();
    let host = start_host_with(FakeVideo::default(), computer(true), |_| {}, accept());
    host.clipboard.copy_files(&[file("a.txt", 10)]);
    let (viewer, session, mut out, _) = visit(&host, 3, computer(true)).await;
    viewer.clipboard.copy_files(&[file("b.txt", 10)]);
    session.set_in_use(true);
    a_while().await;
    assert!(host.clipboard.offered().is_none() && viewer.clipboard.offered().is_none());
    assert_eq!(
        told_after_ctrl_v(&session, &mut out).await,
        Some(PasteProblem::CopiedBefore)
    );

    // Copied once more, they can be pasted.
    viewer.clipboard.copy_again();
    eventually(|| host.clipboard.offered().is_some()).await;
    assert_eq!(told_after_ctrl_v(&session, &mut out).await, None);
    host.clipboard.copy_again();
    eventually(|| viewer.clipboard.offered().is_some()).await;
}

/// Two visits at the same time: only the computer whose window somebody opens learns something.
#[tokio::test(start_paused = true)]
async fn a_visitor_gives_only_after_going_into_the_window() {
    let devices = devices(Setup::default()).await;
    devices.session.set_in_use(false);
    devices.copy(From::Viewer, &[file("a.txt", 10)]);
    a_while().await;
    assert!(devices.there(From::Viewer).is_none());

    let start = Instant::now();
    devices.session.set_in_use(true);
    devices.arrived(From::Viewer).await;
    assert!(start.elapsed() < Duration::from_millis(400));
}

#[tokio::test(start_paused = true)]
async fn every_one_of_the_three_rights_is_needed() {
    let needed = [
        Permission::ControlInput,
        Permission::Clipboard,
        Permission::FileTransfer,
    ];
    for right in needed {
        let mut devices = devices(Setup::default()).await;
        devices.allow(PermissionSet::all().without(right));
        a_while().await;
        for from in BOTH {
            devices.copy(from, &[file("a.txt", 10)]);
        }
        a_while().await;
        for from in BOTH {
            assert!(devices.there(from).is_none(), "{right:?} {from:?}");
        }
        let problem = devices.told_after_ctrl_v().await;
        let expected = match right {
            Permission::FileTransfer => Some(PasteProblem::NotAllowed),
            Permission::Clipboard => Some(PasteProblem::ClipboardNotAllowed),
            // Without the keyboard, Ctrl+V does not even go there.
            _ => None,
        };
        assert_eq!(problem, expected);

        // What was copied while it was not allowed stays here.
        devices.allow(PermissionSet::all());
        a_while().await;
        assert!(devices.there(From::Viewer).is_none());
        let problem = devices.told_after_ctrl_v().await;
        assert_eq!(problem, Some(PasteProblem::CopiedBefore));
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_given_while_the_clipboard_is_switched_off() {
    let mut devices = devices(Setup::default()).await;
    devices
        .copy_and_wait(From::Host, &[file("old.txt", 10)])
        .await;
    devices.session.set_clipboard_sync(false);
    devices.gone(From::Host).await;
    for from in BOTH {
        devices.copy(from, &[file("a.txt", 10)]);
    }
    a_while().await;
    for from in BOTH {
        assert!(devices.there(from).is_none(), "{from:?}");
    }
    let problem = devices.told_after_ctrl_v().await;
    assert_eq!(problem, Some(PasteProblem::ClipboardOff));
}

/// A computer where files cannot be on the clipboard, such as a Linux without FUSE.
#[tokio::test(start_paused = true)]
async fn a_computer_that_cannot_do_it_gets_text_but_no_files() {
    for (host_can, viewer_can) in [(false, true), (true, false)] {
        let mut devices = devices(Setup {
            host_can,
            viewer_can,
            viewer_is_phone: false,
        })
        .await;
        for from in BOTH {
            devices.copy(from, &[file("a.txt", 10)]);
        }
        a_while().await;
        assert!(devices.there(From::Viewer).is_none() && devices.there(From::Host).is_none());
        let problem = devices.told_after_ctrl_v().await;
        assert_eq!(problem, viewer_can.then_some(PasteProblem::NotPossible));

        devices.viewer.clipboard.write_text_for_test("text goes on");
        let text = || devices.host.clipboard.text.lock().unwrap().clone();
        eventually(|| text().as_deref() == Some("text goes on")).await;
        assert!(devices.session.is_active());
    }
}

#[tokio::test(start_paused = true)]
async fn too_many_files_are_told_and_not_given() {
    let mut devices = devices(Setup::default()).await;
    devices.viewer.clipboard.copy_too_many_files();
    a_while().await;
    assert!(devices.there(From::Viewer).is_none());
    let problem = devices.told_after_ctrl_v().await;
    assert_eq!(problem, Some(PasteProblem::TooMany));

    // Copied in the picture: only this side can tell the person.
    devices.host.clipboard.copy_too_many_files();
    let told =
        |event: &ViewerEvent| matches!(event, ViewerEvent::PasteProblem(PasteProblem::TooMany));
    wait_for(&mut devices.out.events, told).await;
    assert!(devices.there(From::Host).is_none());
}

#[tokio::test(start_paused = true)]
async fn links_alone_cannot_be_copied() {
    let mut devices = devices(Setup::default()).await;
    devices.viewer.clipboard.copy_only_links();
    a_while().await;
    assert!(devices.there(From::Viewer).is_none());
    let problem = devices.told_after_ctrl_v().await;
    assert_eq!(problem, Some(PasteProblem::NothingToCopy));
}

/// Otherwise a folder would arrive without a part of it, and nobody would know.
#[tokio::test(start_paused = true)]
async fn a_folder_that_cannot_be_read_is_told_and_not_given() {
    let mut devices = devices(Setup::default()).await;
    devices.viewer.clipboard.copy_a_locked_folder();
    a_while().await;
    assert!(devices.there(From::Viewer).is_none());
    let problem = devices.told_after_ctrl_v().await;
    assert_eq!(problem, Some(PasteProblem::Unreadable));

    devices.host.clipboard.copy_a_locked_folder();
    let told =
        |event: &ViewerEvent| matches!(event, ViewerEvent::PasteProblem(PasteProblem::Unreadable));
    wait_for(&mut devices.out.events, told).await;
}

/// The files of one visitor are on the clipboard of the host. Another visitor must not get them.
#[tokio::test(start_paused = true)]
async fn files_are_not_passed_on_to_a_third_device() {
    let first = devices(Setup::default()).await;
    let (second, session, ..) = visit(&first.host, 4, computer(true)).await;
    session.set_in_use(true);
    a_while().await;
    first
        .copy_and_wait(From::Viewer, &[file("a.txt", 10)])
        .await;
    a_while().await;
    assert!(second.clipboard.offered().is_none());
    assert!(second.clipboard.text.lock().unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn files_of_the_host_go_to_every_visitor_who_may_have_them() {
    let first = devices(Setup::default()).await;
    let (second, ..) = visit(&first.host, 4, computer(true)).await;
    a_while().await;
    first.allow(PermissionSet::all().without(Permission::FileTransfer));
    a_while().await;
    first.copy(From::Host, &[file("a.txt", 10)]);
    eventually(|| second.clipboard.offered().is_some()).await;
    a_while().await;
    assert!(first.there(From::Host).is_none());
}

// ---------- something newer is copied ----------

#[tokio::test(start_paused = true)]
async fn the_last_thing_that_was_copied_wins() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let text_there = || match from {
            From::Viewer => devices.host.clipboard.text.lock().unwrap().clone(),
            From::Host => devices.viewer.clipboard.text.lock().unwrap().clone(),
        };
        for _ in 0..2 {
            devices.copy_and_wait(from, &[file("a.txt", 10)]).await;
            assert!(text_there().is_none());
            // The same text each time: it is new, because files came in between.
            devices.clipboard_at(from).write_text_for_test("text");
            eventually(|| text_there().as_deref() == Some("text")).await;
            assert!(devices.there(from).is_none());
        }
        // Nothing comes back.
        a_while().await;
        let here = devices.clipboard_at(from).text.lock().unwrap().clone();
        assert_eq!(here.as_deref(), Some("text"));
    }
}

/// Paths have the names of people and projects in them.
#[tokio::test(start_paused = true)]
async fn paths_are_not_sent_as_text_when_the_file_manager_is_closed() {
    for from in BOTH {
        for in_window in [true, false] {
            let devices = devices(Setup::default()).await;
            devices.session.set_in_use(in_window);
            devices.copy(from, &[file("a.txt", 10)]);
            a_while().await;
            devices.clipboard_at(from).close_file_manager();
            a_while().await;
            let there = match from {
                From::Viewer => &devices.host.clipboard,
                From::Host => &devices.viewer.clipboard,
            };
            let text = there.text.lock().unwrap().clone();
            assert_eq!(text, None, "{from:?}, in the window: {in_window}");
        }
    }
}

/// The text could be the paths of files.
#[tokio::test(start_paused = true)]
async fn text_waits_until_it_is_clear_that_no_files_are_there() {
    let devices = devices(Setup::default()).await;
    let clipboard = &devices.viewer.clipboard;
    let text_there = || devices.host.clipboard.text.lock().unwrap().clone();
    clipboard.is_busy.store(true, Ordering::SeqCst);
    clipboard.write_text_for_test("text");
    a_while().await;
    assert_eq!(text_there(), None);

    clipboard.is_busy.store(false, Ordering::SeqCst);
    eventually(|| text_there().as_deref() == Some("text")).await;
}

/// Files and text are two things on a phone. Its text must not take the place of the files on the
/// computer, not even when they are gone from the phone.
#[tokio::test(start_paused = true)]
async fn text_that_was_on_a_phone_does_not_come_after_the_files() {
    let mut devices = devices(Setup {
        viewer_is_phone: true,
        ..Setup::default()
    })
    .await;
    let text_at_host = |devices: &Devices| devices.host.clipboard.text.lock().unwrap().clone();
    devices.viewer.clipboard.write_text_for_test("old");
    eventually(|| text_at_host(&devices).as_deref() == Some("old")).await;

    let there = devices
        .copy_and_wait(From::Viewer, &[file("a.jpg", 5)])
        .await;
    a_while().await;
    paste(&there).await.unwrap();
    devices.lines(TransferState::Completed).await;
    devices.viewer.clipboard.close_files();
    devices.gone(From::Viewer).await;
    a_while().await;
    assert_eq!(text_at_host(&devices), None);

    devices.copy_and_wait(From::Host, &[file("b.pdf", 5)]).await;
    a_while().await;
    assert_eq!(text_at_host(&devices), None);
    assert!(devices.there(From::Host).is_some());

    *devices.viewer.clipboard.text.lock().unwrap() = Some("new".to_owned());
    eventually(|| text_at_host(&devices).as_deref() == Some("new")).await;
}

/// The person has just chosen them, so they are there without waiting for the next look.
#[tokio::test(start_paused = true)]
async fn files_that_are_chosen_on_a_phone_go_out_at_once() {
    let devices = devices(Setup::default()).await;
    let before = Instant::now();
    devices.copy(From::Viewer, &[file("a.jpg", 5)]);
    devices.session.look_at_clipboard();
    devices.arrived(From::Viewer).await;
    let took = before.elapsed();
    assert!(took < Duration::from_millis(300), "{took:?}");
}

/// A phone asks before the person chooses files.
#[tokio::test(start_paused = true)]
async fn it_is_known_beforehand_that_nothing_can_be_pasted() {
    let devices = devices(Setup::default()).await;
    assert_eq!(devices.session.why_no_paste(), None);
    devices.session.set_clipboard_sync(false);
    let why = devices.session.why_no_paste();
    assert_eq!(why, Some(PasteProblem::ClipboardOff));
    devices.allow(PermissionSet::all().without(Permission::FileTransfer));
    let is_not_allowed = || devices.session.why_no_paste() == Some(PasteProblem::NotAllowed);
    eventually(is_not_allowed).await;
}

#[tokio::test(start_paused = true)]
async fn files_that_are_copied_there_replace_those_from_here() {
    let devices = devices(Setup::default()).await;
    devices
        .copy_and_wait(From::Viewer, &[file("from the viewer", 10)])
        .await;
    let there = devices
        .copy_and_wait(From::Host, &[file("from the host", 10)])
        .await;
    assert_eq!(there.list().entries()[0].name, "from the host");
    assert!(devices.there(From::Viewer).is_none());
    a_while().await;
    paste(&there).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_paste_goes_on_when_something_new_is_copied() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let empty = file("empty.txt", 0);
        let files = [file("big.bin", 90_000), file("later.txt", 100), empty];
        let copied = devices.copy(from, &files);
        let old = devices.arrived(from).await;
        let mut file_there = OpenFile::new(old.clone(), 0).unwrap();
        file_there.read(0, 1_000).await.unwrap();

        devices.copy_and_wait(from, &[file("new.txt", 10)]).await;
        let rest = file_there.read(1_000, 89_000).await.unwrap();
        assert_eq!(rest, copied.contents(0)[1_000..]);
        assert_eq!(paste_file(&old, 1).await.unwrap(), copied.contents(1));
        devices.lines(TransferState::Completed).await;
        a_while().await;
        assert_eq!(paste_file(&old, 2).await.unwrap(), b"", "{from:?}");

        // Now that it is over, nobody can read the old ones any more.
        tokio::time::sleep(SILENCE + A_WHILE).await;
        assert_eq!(paste_file(&old, 1).await, Err(CopiedFileError::Stopped));
        assert_eq!(copied.opened(), 3, "{from:?}");
    }
}

/// A file manager asks "Replace or skip?" in the middle, and the person has lunch first.
#[tokio::test(start_paused = true)]
async fn a_paste_that_waits_for_the_person_goes_on_when_something_new_is_copied() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let copied = devices.copy(from, &[file("a.txt", 100), file("b.txt", 200)]);
        let old = devices.arrived(from).await;
        paste_file(&old, 0).await.unwrap();
        devices.copy_and_wait(from, &[file("new.txt", 10)]).await;
        tokio::time::sleep(SILENCE * 2).await;
        let rest = paste_file(&old, 1).await;
        assert_eq!(rest.unwrap(), copied.contents(1), "{from:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_paste_that_began_with_an_empty_file_goes_on_too() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let copied = devices.copy(from, &[file("empty.txt", 0), file("later.txt", 100)]);
        let old = devices.arrived(from).await;
        paste_file(&old, 0).await.unwrap();
        devices.copy_and_wait(from, &[file("new.txt", 10)]).await;
        let rest = paste_file(&old, 1).await;
        assert_eq!(rest.unwrap(), copied.contents(1), "{from:?}");
    }
}

/// The side with the files is done when the last bytes are on their way. Then it would refuse them
/// if somebody asked once more.
#[tokio::test(start_paused = true)]
async fn an_old_file_is_not_asked_for_again_at_its_end() {
    // The first time it has to let others go first, the second time nobody reads on.
    for pause in [Duration::from_secs(11), SILENCE * 2 + A_WHILE] {
        for from in BOTH {
            let devices = devices(Setup::default()).await;
            let copied = devices.copy(from, &[file("old.bin", 4_000)]);
            let there = devices.arrived(from).await;
            let mut old = OpenFile::new(there, 0).unwrap();
            old.read(0, 1_000).await.unwrap();
            let there = devices
                .copy_and_wait(from, &[file("new.bin", 90_000)])
                .await;
            let mut new = OpenFile::new(there, 0).unwrap();
            new.read(0, 1_000).await.unwrap();

            tokio::time::sleep(pause).await;
            let rest = old.read(1_000, 3_000).await;
            assert!(rest.is_ok(), "{from:?} {pause:?}: {rest:?}");
            assert_eq!(rest.unwrap(), copied.contents(0)[1_000..]);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_pause_at_the_end_of_a_file_makes_no_second_paste() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let there = devices.copy_and_wait(from, &[file("a.bin", 4_000)]).await;
        let mut pasted = OpenFile::new(there, 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        tokio::time::sleep(SILENCE * 2 + A_WHILE).await;
        pasted.read(1_000, 3_000).await.unwrap();
        tokio::time::sleep(SILENCE + A_WHILE).await;
        assert_eq!(devices.logged(), [(direction(from), 1, 4_000)], "{from:?}");
    }
}

/// Looking up a folder on a slow drive takes a while. Until then nothing old can be pasted.
#[tokio::test(start_paused = true)]
async fn old_files_leave_the_clipboard_before_the_new_ones_are_looked_up() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        devices.copy_and_wait(from, &[file("old.txt", 10)]).await;
        let clipboard = devices.clipboard_at(from);
        clipboard.is_slow.store(true, Ordering::SeqCst);
        devices.copy(from, &[file("new.txt", 10)]);
        devices.gone(from).await;
        clipboard.is_slow.store(false, Ordering::SeqCst);
        devices.arrived(from).await;
    }
}

/// Somebody copies too many files while older ones are pasted. Then these are not what the next
/// Ctrl+V means.
#[tokio::test(start_paused = true)]
async fn old_files_leave_the_clipboard_also_while_they_are_pasted() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let copied = devices.copy(from, &[file("big.bin", 90_000)]);
        let there = devices.arrived(from).await;
        let mut pasted = OpenFile::new(there, 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        devices.clipboard_at(from).copy_too_many_files();
        devices.gone(from).await;
        let rest = pasted.read(1_000, 89_000).await.unwrap();
        assert_eq!(rest, copied.contents(0)[1_000..], "{from:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn old_files_that_nobody_pasted_cannot_be_read_any_more() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let copied = devices.copy(from, &[file("old.txt", 10)]);
        let old = devices.arrived(from).await;
        devices.copy_and_wait(from, &[file("new.txt", 10)]).await;
        assert_eq!(paste_file(&old, 0).await, Err(CopiedFileError::Stopped));
        assert_eq!(copied.opened(), 0);
    }
}

// ---------- a paste is stopped ----------

#[derive(Clone, Copy, Debug)]
enum StoppedBy {
    Cancel(From),
    TakingARightAway,
    TheSetting,
    TheSwitch,
    /// Somebody ends the visit.
    Leaving,
    LosingTheNetwork,
}

/// Both sides are told, and the program that pastes gets an error.
async fn stop_a_paste(from: From, by: StoppedBy) {
    let mut devices = devices(Setup::default()).await;
    let there = devices
        .copy_and_wait(from, &[file("big.bin", 900_000)])
        .await;
    let mut pasted = OpenFile::new(there.clone(), 0).unwrap();
    pasted.read(0, 1_000).await.unwrap();
    let (at_host, at_viewer) = devices.lines(TransferState::InProgress).await;

    let reading = tokio::spawn(async move { pasted.read(1_000, 899_000).await });
    tokio::task::yield_now().await;
    let start = Instant::now();
    match by {
        StoppedBy::Cancel(From::Host) => {
            assert!(devices.host.service.stop_transfer(&at_host.transfer_id));
        }
        StoppedBy::Cancel(From::Viewer) => {
            assert!(devices.session.stop_transfer(&at_viewer.transfer_id));
        }
        StoppedBy::TakingARightAway => {
            devices.allow(PermissionSet::all().without(Permission::FileTransfer));
        }
        StoppedBy::TheSetting => devices.host.service.update_policy(HostPolicy {
            clipboard_enabled: false,
            ..devices.host.service.policy()
        }),
        StoppedBy::TheSwitch => devices.session.set_clipboard_sync(false),
        StoppedBy::Leaving => devices.session.disconnect(),
        StoppedBy::LosingTheNetwork => devices.wire.lose(),
    }
    let result = reading.await.unwrap();
    assert_eq!(result, Err(CopiedFileError::Stopped), "{from:?} {by:?}");
    assert!(start.elapsed() < Duration::from_secs(1), "{from:?} {by:?}");
    let (at_host, at_viewer) = devices.lines(TransferState::Stopped).await;
    assert!(at_host.bytes_done > 0 && at_viewer.bytes_done > 0);
    assert_eq!(paste_file(&there, 0).await, Err(CopiedFileError::Stopped));
    // What was read is written down, also when it was not everything.
    eventually(|| devices.logged().len() == 1).await;

    if matches!(by, StoppedBy::Cancel(_)) {
        // It ends the paste, not the copy: the same files can be pasted again.
        let is_new = |now: Arc<dyn CopiedFiles>| !Arc::ptr_eq(&there, &now);
        eventually(|| devices.there(from).is_some_and(is_new)).await;
        paste(&devices.arrived(from).await).await.unwrap();
        devices.lines(TransferState::Completed).await;
    } else {
        devices.gone(from).await;
    }
}

#[tokio::test(start_paused = true)]
async fn cancel_stops_a_paste_on_both_sides() {
    for from in BOTH {
        for who in BOTH {
            stop_a_paste(from, StoppedBy::Cancel(who)).await;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn after_cancel_nothing_older_comes_back() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let old = [file("big.bin", 900_000)];
        let old = devices.copy_and_wait(from, &old).await;
        let mut pasted = OpenFile::new(old, 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        let (at_host, _) = devices.lines(TransferState::InProgress).await;
        let new = devices.copy_and_wait(from, &[file("new.txt", 10)]).await;

        assert!(devices.host.service.stop_transfer(&at_host.transfer_id));
        devices.lines(TransferState::Stopped).await;
        a_while().await;
        // Also not the new one a second time.
        assert!(Arc::ptr_eq(&new, &devices.arrived(from).await));
    }
}

/// Somebody saves a file while an older copy of it is on its way.
#[tokio::test(start_paused = true)]
async fn a_changed_file_brings_back_nothing_older() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let old = [file("report.docx", 90_000).changed_from(50_000)];
        let old = devices.copy_and_wait(from, &old).await;
        let mut pasted = OpenFile::new(old, 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        let new = devices.copy_and_wait(from, &[file("new.txt", 10)]).await;

        let end = pasted.read(1_000, 89_000).await;
        assert_eq!(end, Err(CopiedFileError::Changed));
        a_while().await;
        // Also not the new one a second time.
        assert!(Arc::ptr_eq(&new, &devices.arrived(from).await), "{from:?}");
    }
}

/// To look up many files on a network drive takes a while.
#[tokio::test(start_paused = true)]
async fn after_cancel_the_files_come_back_also_from_a_slow_drive() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let there = devices
            .copy_and_wait(from, &[file("big.bin", 900_000)])
            .await;
        let mut pasted = OpenFile::new(there.clone(), 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        let (at_host, _) = devices.lines(TransferState::InProgress).await;

        let is_slow = &devices.clipboard_at(from).is_slow;
        is_slow.store(true, Ordering::SeqCst);
        assert!(devices.host.service.stop_transfer(&at_host.transfer_id));
        tokio::time::sleep(SILENCE * 4).await;
        is_slow.store(false, Ordering::SeqCst);
        let is_new = |now: Arc<dyn CopiedFiles>| !Arc::ptr_eq(&there, &now);
        eventually(|| devices.there(from).is_some_and(is_new)).await;
    }
}

/// The visitor copied something of their own meanwhile, outside of the window of the session.
#[tokio::test(start_paused = true)]
async fn files_that_are_offered_again_do_not_replace_what_was_copied_here() {
    for by_cancel in [true, false] {
        let mut devices = devices(Setup::default()).await;
        let big = [file("report.docx", 900_000).changed_from(500_000)];
        let there = devices.copy_and_wait(From::Host, &big).await;
        let mut pasted = OpenFile::new(there, 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        let (at_host, _) = devices.lines(TransferState::InProgress).await;

        devices.session.set_in_use(false);
        devices.copy(From::Viewer, &[file("mine.txt", 10)]);
        if by_cancel {
            assert!(devices.host.service.stop_transfer(&at_host.transfer_id));
            devices.lines(TransferState::Stopped).await;
        } else {
            let end = pasted.read(1_000, 899_000).await;
            assert_eq!(end, Err(CopiedFileError::Changed));
        }
        a_while().await;
        assert!(devices.there(From::Host).is_none(), "{by_cancel}");
        let mine = devices.viewer.clipboard.copied_here().unwrap();
        assert!(mine.is_some(), "{by_cancel}");
    }
}

/// As with everything that was copied before: whoever switches it on again decides anew.
#[tokio::test(start_paused = true)]
async fn after_cancel_and_the_switch_nothing_comes_back() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let old = [file("big.bin", 900_000)];
        let old = devices.copy_and_wait(from, &old).await;
        let mut pasted = OpenFile::new(old, 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        let (at_host, _) = devices.lines(TransferState::InProgress).await;

        assert!(devices.host.service.stop_transfer(&at_host.transfer_id));
        devices.lines(TransferState::Stopped).await;
        devices.session.set_clipboard_sync(false);
        a_while().await;
        devices.session.set_clipboard_sync(true);
        a_while().await;
        assert!(devices.there(from).is_none(), "{from:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_paste_stops_when_it_is_not_allowed_any_more() {
    for from in BOTH {
        stop_a_paste(from, StoppedBy::TakingARightAway).await;
        stop_a_paste(from, StoppedBy::TheSetting).await;
        stop_a_paste(from, StoppedBy::TheSwitch).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_paste_stops_when_the_visit_ends() {
    for from in BOTH {
        stop_a_paste(from, StoppedBy::Leaving).await;
        stop_a_paste(from, StoppedBy::LosingTheNetwork).await;
    }
}

#[tokio::test(start_paused = true)]
async fn files_leave_the_clipboard_when_the_visit_ends() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        devices.copy_and_wait(from, &[file("a.txt", 10)]).await;
        devices.session.disconnect();
        devices.gone(from).await;
        assert!(devices.logged().is_empty());
    }
}

// ---------- something is wrong with a file ----------

#[tokio::test(start_paused = true)]
async fn a_paste_does_not_wait_longer_than_30_seconds() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let silent = [file("on a broken drive", 9_000).silent_from(5_000)];
        let there = devices.copy_and_wait(from, &silent).await;
        let start = Instant::now();
        assert_eq!(paste_file(&there, 0).await, Err(CopiedFileError::Silent));
        assert!(start.elapsed() <= SILENCE + Duration::from_secs(1));
        // The side that pastes says that something went wrong.
        let is_it = |update: &TransferUpdate| update.state == TransferState::Failed;
        match from {
            From::Host => {
                let failed = |event: &ViewerEvent| matches!(event, ViewerEvent::Transfer(update) if is_it(update));
                wait_for(&mut devices.out.events, failed).await;
            }
            From::Viewer => {
                let failed = |event: &HostEvent| matches!(event, HostEvent::Transfer(update) if is_it(update));
                wait_for(&mut devices.host.events, failed).await;
            }
        }
        assert!(devices.session.is_active());
    }
}

#[tokio::test(start_paused = true)]
async fn a_file_that_cannot_be_read_does_not_stop_the_others() {
    let mut devices = devices(Setup::default()).await;
    let files = [
        file("secret.txt", 9_000).unreadable_from(0),
        file("a.txt", 9_000),
    ];
    let there = devices.copy_and_wait(From::Viewer, &files).await;
    assert_eq!(
        paste_file(&there, 0).await,
        Err(CopiedFileError::Unreadable)
    );
    devices.lines(TransferState::Failed).await;
    assert_eq!(paste_file(&there, 1).await.unwrap().len(), 9_000);
}

/// A person who presses "Skip" twenty times does not want to close twenty lines.
#[tokio::test(start_paused = true)]
async fn one_paste_has_one_line_also_when_many_files_fail() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let mut files = vec![file("first.txt", 9_000)];
        files.extend((0..20).map(|n| file(&format!("{n}.txt"), 9_000).unreadable_from(0)));
        files.push(file("last.txt", 9_000));
        let there = devices.copy_and_wait(from, &files).await;
        paste_file(&there, 0).await.unwrap();
        for place in 1..=20 {
            let end = paste_file(&there, place).await;
            assert_eq!(end, Err(CopiedFileError::Unreadable));
        }
        paste_file(&there, 21).await.unwrap();
        tokio::time::sleep(SILENCE + A_WHILE).await;

        let lines = devices.all_lines();
        let ids: HashSet<_> = lines.iter().map(|line| line.transfer_id).collect();
        assert_eq!(ids.len(), 2, "one at each side");
        for id in ids {
            let last = lines.iter().rfind(|line| line.transfer_id == id).unwrap();
            assert_eq!(last.state, TransferState::Failed, "{from:?}");
        }
    }
}

/// A file manager offers to try again.
#[tokio::test(start_paused = true)]
async fn a_file_that_arrives_at_the_second_try_is_no_problem() {
    for size in [9_000, 0] {
        let mut devices = devices(Setup::default()).await;
        let first = file("a.txt", size).unreadable_once();
        let files = [first, file("b.txt", 9_000)];
        let there = devices.copy_and_wait(From::Host, &files).await;
        paste_file(&there, 0).await.unwrap_err();
        devices.lines(TransferState::Failed).await;
        paste(&there).await.unwrap();
        devices.lines(TransferState::Completed).await;
    }
}

/// It has contents by now, and nobody would miss them.
#[tokio::test(start_paused = true)]
async fn an_empty_file_that_changed_fails_too() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let files = [file("new.txt", 0).changed_from(0), file("empty.txt", 0)];
        let there = devices.copy_and_wait(from, &files).await;
        assert_eq!(paste_file(&there, 1).await.unwrap(), b"");
        let end = paste_file(&there, 0).await;
        assert_eq!(end, Err(CopiedFileError::Changed));
        devices.lines(TransferState::Failed).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_file_that_changed_fails_and_the_files_are_listed_again() {
    for from in BOTH {
        let mut devices = devices(Setup::default()).await;
        let changed = [file("report.docx", 9_000).changed_from(8_000)];
        let old = devices.copy_and_wait(from, &changed).await;
        assert_eq!(paste_file(&old, 0).await, Err(CopiedFileError::Changed));
        devices.lines(TransferState::Failed).await;
        // The new list has the new size, so pasting once more works.
        let is_new = |now: Arc<dyn CopiedFiles>| !Arc::ptr_eq(&old, &now);
        eventually(|| devices.there(from).is_some_and(is_new)).await;
    }
}

/// Behind a lock screen nobody sees what leaves the computer.
#[tokio::test(start_paused = true)]
async fn no_paste_begins_while_the_other_side_is_locked() {
    for from in BOTH {
        let devices = devices(Setup::default()).await;
        let there = devices
            .copy_and_wait(from, &[file("big.bin", 50_000)])
            .await;
        let is_locked = &devices.clipboard_at(from).is_locked;
        is_locked.store(true, Ordering::SeqCst);
        assert_eq!(paste_file(&there, 0).await, Err(CopiedFileError::Stopped));

        is_locked.store(false, Ordering::SeqCst);
        let mut pasted = OpenFile::new(there.clone(), 0).unwrap();
        pasted.read(0, 1_000).await.unwrap();
        // One that is running goes on.
        is_locked.store(true, Ordering::SeqCst);
        assert_eq!(pasted.read(1_000, 49_000).await.unwrap().len(), 49_000);
    }
}

// ---------- over the real network ----------

/// The longest list there can be, with names that are as long as a name can be.
#[tokio::test(flavor = "multi_thread")]
async fn the_longest_list_arrives() {
    let host = start_host(|_| {}, accept());
    let viewer = new_viewer();
    let (session, _out) =
        connect(&viewer, request(host.address, ViewerCredentials::Attended)).await;
    let session = session.unwrap();
    session.set_in_use(true);
    tokio::time::sleep(Duration::from_millis(600)).await;
    let long = "ß".repeat(120);
    let files: Vec<_> = (0..MAX_COPIED_ENTRIES)
        .map(|number| file(&format!("{number:05} {long}"), 3))
        .collect();
    let copied = viewer.clipboard.copy_files(&files);
    eventually(|| host.clipboard.offered().is_some()).await;
    let there = host.clipboard.offered().unwrap();
    assert_eq!(there.list(), copied.list());
    let last = MAX_COPIED_ENTRIES - 1;
    assert_eq!(
        paste_file(&there, last).await.unwrap(),
        copied.contents(last)
    );
}
