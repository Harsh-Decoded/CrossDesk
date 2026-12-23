//! What others hear, and what stays behind, when a session, a right or the whole app ends.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cdrp_app::{Answer, AppError, Change, ConnectFailure, NewPassword, SessionNews, send_file};
use cdrp_application::viewer::ViewerSession;
use cdrp_presentation::{Access, FileAction, FileRow, NoteKind, Rights};
use support::{ALL_RIGHTS, Device, PASSWORD, Screen, eventually, free_port};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;
use zeroize::Zeroizing;

const FILM_BYTES: u64 = 900_000_000;

fn password() -> Option<NewPassword> {
    Some(NewPassword {
        password: Zeroizing::new(PASSWORD.to_owned()),
        rights: ALL_RIGHTS,
    })
}

/// A laptop that is connected to a desk computer.
struct Visit {
    desk: Device,
    laptop: Device,
    session: ViewerSession,
    screen: Arc<Screen>,
}

impl Visit {
    async fn start() -> Self {
        let desk = Device::new("Front desk PC");
        let laptop = Device::new("Ana's laptop");
        desk.app
            .set_access(Access::AskOrPassword, password())
            .unwrap();
        let (connected, screen) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
        let session = connected.unwrap().session;
        eventually(|| !desk.overview().people.persons.is_empty()).await;
        Self {
            desk,
            laptop,
            session,
            screen,
        }
    }

    fn person(&self) -> String {
        self.desk.overview().people.persons.remove(0).session_id
    }

    /// Starts sending a file that takes long, and waits until it is really moving at both ends.
    async fn send_a_film(&self, way: Way) -> JoinHandle<Result<(), AppError>> {
        let film = self.laptop.folder.path().join("film.mkv");
        std::fs::File::create(&film)
            .unwrap()
            .set_len(FILM_BYTES)
            .unwrap();
        let sending = match way {
            Way::ToTheDesk => {
                let session = self.session.clone();
                tokio::spawn(async move { send_file(&session, &film).await })
            }
            Way::FromTheDesk => {
                let (app, person) = (Arc::clone(&self.desk.app), self.person());
                tokio::spawn(async move { app.send_to_person(&person, &film).await })
            }
        };
        let note = |device: &Device| {
            device
                .overview()
                .files
                .first()
                .map(|file| file.note.clone())
        };
        for device in [&self.desk, &self.laptop] {
            eventually(|| note(device).is_some_and(|note| !note.contains(" 0 of"))).await;
        }
        sending
    }

    /// Neither end has a half file.
    async fn no_half_file_stays(&self) {
        for device in [&self.desk, &self.laptop] {
            eventually(|| half_files(device.folder.path()).is_empty()).await;
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Way {
    ToTheDesk,
    FromTheDesk,
}

fn half_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(half_files(&path));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "part")
        {
            found.push(path);
        }
    }
    found
}

/// Why the session ended, as its window says it.
async fn end_of(screen: &Screen) -> NoteKind {
    let ended = || {
        let news = screen.news.lock().unwrap();
        news.iter().find_map(|news| match news {
            SessionNews::Ended(note) => Some(note.kind),
            _ => None,
        })
    };
    eventually(|| ended().is_some()).await;
    ended().unwrap()
}

fn why(failure: ConnectFailure) -> NoteKind {
    match failure {
        ConnectFailure::Note(note) => note.kind,
        ConnectFailure::Cancelled => panic!("cancelled"),
    }
}

// ---------------------------------------------------------------- a session ends during a file

async fn a_session_ends_during_a_file(way: Way) {
    let visit = Visit::start().await;
    let sending = visit.send_a_film(way).await;

    visit.desk.app.end_person(&visit.person()).unwrap();
    end_of(&visit.screen).await;
    let _ = sending.await.unwrap();

    visit.no_half_file_stays().await;
    for device in [&visit.desk, &visit.laptop] {
        assert_eq!(device.overview().files, [], "the line came back");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_ends_while_a_file_comes_in_leaves_nothing_behind() {
    a_session_ends_during_a_file(Way::ToTheDesk).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_ends_while_a_file_goes_out_leaves_nothing_behind() {
    a_session_ends_during_a_file(Way::FromTheDesk).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_finished_keeps_its_line_until_the_session_ends() {
    let visit = Visit::start().await;
    let plan = visit.laptop.folder.path().join("floor-plan.pdf");
    std::fs::write(&plan, b"not really a plan").unwrap();
    send_file(&visit.session, &plan).await.unwrap();

    let shown = |device: &Device, action| {
        let files = device.overview().files;
        files.iter().any(|file| file.action == action)
    };
    eventually(|| shown(&visit.desk, FileAction::Show)).await;
    assert!(shown(&visit.laptop, FileAction::Close));

    visit.session.disconnect();
    for device in [&visit.desk, &visit.laptop] {
        eventually(|| device.overview().files.is_empty()).await;
    }
    // Too late: that session is over.
    send_file(&visit.session, &plan).await.unwrap();
    assert_eq!(visit.laptop.overview().files, []);
}

// ---------------------------------------------------------------- a right is taken away

async fn files_are_taken_away(way: Way, take_away: impl Fn(&Visit)) {
    let visit = Visit::start().await;
    let sending = visit.send_a_film(way).await;

    take_away(&visit);

    // Whoever sends is not told twice: the line says it.
    assert_eq!(sending.await.unwrap(), Ok(()));
    let is_stopped = |file: &FileRow| (file.note.as_str(), file.busy) == ("Stopped", false);
    for device in [&visit.desk, &visit.laptop] {
        eventually(|| device.overview().files.first().is_some_and(is_stopped)).await;
    }
    visit.no_half_file_stays().await;
    assert!(visit.session.is_active(), "only the file ends");
}

fn from_this_person(visit: &Visit) {
    let no_files = Rights {
        files: false,
        ..ALL_RIGHTS
    };
    visit.desk.app.allow(&visit.person(), no_files).unwrap();
}

fn from_everybody(visit: &Visit) {
    visit.desk.app.change(Change::ShareFiles(false)).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_comes_in_stops_when_this_person_may_not_send_any_more() {
    files_are_taken_away(Way::ToTheDesk, from_this_person).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_goes_out_stops_when_this_person_may_not_have_it_any_more() {
    files_are_taken_away(Way::FromTheDesk, from_this_person).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_comes_in_stops_when_files_are_switched_off() {
    files_are_taken_away(Way::ToTheDesk, from_everybody).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_goes_out_stops_when_files_are_switched_off() {
    files_are_taken_away(Way::FromTheDesk, from_everybody).await;
}

// ---------------------------------------------------------------- nobody can connect any more

#[tokio::test(flavor = "multi_thread")]
async fn after_nobody_the_other_side_reads_that_it_was_ended_there() {
    let visit = Visit::start().await;
    visit.desk.app.set_access(Access::Nobody, None).unwrap();
    assert_eq!(end_of(&visit.screen).await, NoteKind::EndedThere);
}

#[tokio::test(flavor = "multi_thread")]
async fn after_another_port_the_other_side_reads_that_it_was_ended_there() {
    let visit = Visit::start().await;
    let port = free_port();
    let change = Change::Port(port.to_string());
    visit.desk.app.change(change).unwrap();

    // The new port works at once, whoever still leaves through the old one.
    let address = format!("127.0.0.1:{port}");
    let (again, new_screen) = visit.laptop.connect(&address, Some(PASSWORD)).await;
    let again = again.unwrap().session;

    assert_eq!(end_of(&visit.screen).await, NoteKind::EndedThere);
    assert!(again.is_active() && new_screen.news.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn when_the_app_closes_the_other_side_reads_that_it_was_ended_there() {
    let Visit {
        desk,
        laptop: _laptop,
        session: _session,
        screen,
    } = Visit::start().await;
    drop(desk);
    assert_eq!(end_of(&screen).await, NoteKind::EndedThere);
}

/// A program that ends takes its unsent messages with it.
#[test]
fn quitting_waits_until_the_other_side_was_told() {
    let desk_program = Runtime::new().unwrap();
    let laptop_program = Runtime::new().unwrap();
    let desk = desk_program.block_on(async { Device::new("Front desk PC") });
    let laptop = laptop_program.block_on(async { Device::new("Ana's laptop") });
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let address = desk.address();
    let (connected, screen) = laptop_program.block_on(laptop.connect(&address, Some(PASSWORD)));
    assert!(connected.is_ok());

    desk.app.quit();
    desk_program.shutdown_background();

    let told = laptop_program.block_on(end_of(&screen));
    assert_eq!(told, NoteKind::EndedThere);
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_is_quick_when_nobody_is_connected() {
    let desk = Device::new("Front desk PC");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let started = Instant::now();
    desk.app.quit();
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(!desk.app.is_reachable());
}

/// Someone changes their mind while the people who were connected are still being told.
#[tokio::test(flavor = "multi_thread")]
async fn after_nobody_the_same_port_can_be_used_again_at_once() {
    let visit = Visit::start().await;
    visit.desk.app.set_access(Access::Nobody, None).unwrap();
    visit
        .desk
        .app
        .set_access(Access::OnlyPassword, None)
        .unwrap();
    let address = visit.desk.address();
    let (again, _) = visit.laptop.connect(&address, Some(PASSWORD)).await;
    assert!(again.is_ok());
    assert_eq!(end_of(&visit.screen).await, NoteKind::EndedThere);
}

// ---------------------------------------------------------------- a setting changes during a question

const YES: Answer = Answer {
    allow: true,
    rights: ALL_RIGHTS,
    always: true,
};

/// Someone asks, the person at the desk changes something, and then says yes.
async fn yes_after(change: impl Fn(&Device)) -> (Device, Device, Result<Rights, NoteKind>) {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let address = desk.address();
    let answering = async {
        eventually(|| desk.overview().ask.is_some()).await;
        let ask = desk.overview().ask.unwrap();
        change(&desk);
        desk.app.answer(&ask.id, YES);
    };
    let ((connected, _), ()) = tokio::join!(laptop.connect(&address, None), answering);
    let result = match connected {
        Ok(connected) => Ok(connected.remote.rights),
        Err(failure) => Err(why(failure)),
    };
    (desk, laptop, result)
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_switched_off_during_a_question_is_not_given() {
    let (desk, _laptop, rights) = yes_after(|desk| {
        desk.app.change(Change::ShareClipboard(false)).unwrap();
        desk.app.change(Change::ShareFiles(false)).unwrap();
    })
    .await;
    let only_control = Rights {
        control: true,
        ..Rights::default()
    };
    assert_eq!(rights, Ok(only_control));
    assert_eq!(desk.overview().people.persons[0].rights, only_control);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_yes_does_not_count_once_nobody_is_asked_any_more() {
    let (desk, _laptop, result) = yes_after(|desk| {
        desk.app.set_access(Access::OnlyPassword, None).unwrap();
    })
    .await;
    assert_eq!(result, Err(NoteKind::NeedsPassword));
    assert!(desk.overview().ask.is_none());
    assert!(desk.overview().devices.trusted.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_yes_does_not_count_once_nobody_may_connect() {
    let (desk, _laptop, result) = yes_after(|desk| {
        desk.app.set_access(Access::Nobody, None).unwrap();
    })
    .await;
    assert_eq!(result, Err(NoteKind::Declined));
    assert!(desk.overview().people.persons.is_empty());
    assert!(desk.overview().devices.trusted.is_empty());
}
