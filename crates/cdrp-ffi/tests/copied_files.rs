//! Copy and paste of files between a phone app and a computer. The rules are tested in `cdrp-app`;
//! this is about the way through Kotlin and Swift.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use cdrp_presentation::{Access, FileAction, FileRow};
use crossdesk_ffi::RemoteSession;
use support::files::{Door, Downloads, Photo};
use support::{Desktop, PASSWORD, Phone, started, wait_until};

struct Visit {
    desktop: Desktop,
    phone: Phone,
    downloads: Downloads,
    session: Arc<RemoteSession>,
}

impl Visit {
    fn start() -> Self {
        let desktop = Desktop::new();
        let port = desktop.share();
        let downloads = Downloads::default();
        let phone = Phone::with_downloads("Pixel", &downloads);
        let session = started(phone.connect(port, Some(PASSWORD), &Arc::default()));
        assert!(session.can_offer_files());
        // What was on a clipboard before is not shared.
        std::thread::sleep(std::time::Duration::from_millis(1_500));
        Self {
            desktop,
            phone,
            downloads,
            session,
        }
    }

    fn copy_on_desktop(&self, files: &[(&str, &[u8])]) {
        let folder = self.desktop.folder.path().join("Plans");
        std::fs::create_dir_all(&folder).unwrap();
        for (name, bytes) in files {
            std::fs::write(folder.join(name), bytes).unwrap();
        }
        self.desktop.clipboard.copy(vec![folder]);
    }

    /// Waits for the line to have this button.
    fn line(&self, action: FileAction) -> FileRow {
        wait_until(|| {
            self.phone
                .only_line()
                .is_some_and(|row| row.action == action)
        });
        self.phone.only_line().unwrap()
    }
}

#[test]
fn chosen_files_are_read_by_the_app_and_let_go() {
    let visit = Visit::start();
    let photo = Photo::new(b"a gate");
    visit.session.offer_files(vec![photo.chosen("gate.jpg")]);
    visit.line(FileAction::Paste);
    let clipboard = &visit.desktop.clipboard;
    wait_until(|| clipboard.offered() == ["gate.jpg"]);

    let pasted = visit.desktop.runtime.block_on(clipboard.paste()).unwrap();
    assert_eq!(pasted, [b"a gate"]);
    wait_until(|| visit.phone.only_line().is_none());

    let photo = Photo::new(b"a roof");
    visit.session.offer_files(vec![photo.chosen("roof.jpg")]);
    let line = visit.line(FileAction::Paste);
    visit.phone.core.close_file(line.id);
    assert!(visit.phone.only_line().is_none());
    wait_until(|| photo.is_let_go.load(Ordering::SeqCst));
}

#[test]
fn copied_files_go_to_the_downloads_of_the_system() {
    let visit = Visit::start();
    visit.copy_on_desktop(&[("ground.pdf", b"door left"), ("roof.pdf", b"")]);
    let line = visit.line(FileAction::Save);
    visit.session.save_files(Some(1_000));
    let saved = visit.line(FileAction::Show);
    assert_eq!(saved.session_id, visit.session.id());
    assert_eq!(
        (saved.id, saved.paths),
        (line.id.clone(), vec!["Plans".to_owned()])
    );
    assert_eq!(
        visit.downloads.names(),
        ["Plans/ground.pdf", "Plans/roof.pdf"]
    );
    assert_eq!(
        visit.downloads.complete.lock().unwrap()["Plans/ground.pdf"],
        b"door left"
    );
    assert_eq!(*visit.downloads.hidden.lock().unwrap(), 0);

    visit.phone.core.close_file(line.id);
    assert!(visit.phone.only_line().is_none());
}

#[test]
fn a_file_that_cannot_be_written_is_discarded() {
    let visit = Visit::start();
    visit.downloads.is_full.store(true, Ordering::SeqCst);
    visit.copy_on_desktop(&[("ground.pdf", b"door left")]);
    visit.line(FileAction::Save);
    visit.session.save_files(None);
    wait_until(|| visit.phone.only_line().is_some_and(|row| row.problem));
    wait_until(|| *visit.downloads.hidden.lock().unwrap() == 0);
    assert!(visit.downloads.names().is_empty());

    visit.downloads.is_full.store(false, Ordering::SeqCst);
    visit.session.save_files(None);
    visit.line(FileAction::Show);
    assert_eq!(visit.downloads.names(), ["Plans/ground.pdf"]);
}

#[test]
fn files_that_are_sent_go_to_the_downloads_of_the_system_too() {
    let visit = Visit::start();
    let plan = visit.desktop.folder.path().join("floor-plan.pdf");
    std::fs::write(&plan, b"door left").unwrap();
    let app = &visit.desktop.app;
    let phone = app.overview(&[]).people.persons.remove(0).session_id;
    let sending = app.send_to_person(&phone, &plan);
    visit.desktop.runtime.block_on(sending).unwrap();
    let line = visit.line(FileAction::Show);
    assert_eq!(line.paths, ["floor-plan.pdf"]);

    // The other way round: somebody else controls the phone.
    let port = visit.phone.share(Access::OnlyPassword);
    let tablet = Phone::new("iPad");
    let session = started(tablet.connect(port, Some(PASSWORD), &Arc::default()));
    let plan = plan.display().to_string();
    session.send_file(plan).unwrap();
    let expected = ["floor-plan.pdf", "floor-plan.pdf (2)"];
    wait_until(|| visit.downloads.names() == expected);

    // The page of the session shows only its own lines.
    assert_eq!(visit.phone.overview().files.len(), 2);
    let own = visit.phone.core.files_of(visit.session.id());
    assert_eq!(own, [line]);
}

// ---------------------------------------------------------------- slow phones

impl Visit {
    /// The person taps "Cancel" while a call to the phone waits at the door, and then "Save".
    fn cancel_at(&self, door: &Door) {
        let line = self.line(FileAction::Save);
        door.shut();
        self.session.save_files(None);
        door.wait_for_somebody();
        self.session.stop_file(line.id);
        std::thread::sleep(std::time::Duration::from_millis(200));
        door.open();
        self.line(FileAction::Save);
    }
}

#[test]
fn a_file_that_was_finished_after_cancel_is_not_saved_twice() {
    let visit = Visit::start();
    visit.copy_on_desktop(&[("ground.pdf", b"door left"), ("roof.pdf", b"red")]);
    visit.cancel_at(&visit.downloads.at_finish);
    visit.session.save_files(None);
    visit.line(FileAction::Show);
    let expected = ["Plans/ground.pdf", "Plans/roof.pdf"];
    assert_eq!(visit.downloads.names(), expected);
}

#[test]
fn a_folder_that_was_made_after_cancel_is_not_made_twice() {
    let visit = Visit::start();
    visit.copy_on_desktop(&[("ground.pdf", b"door left")]);
    visit.cancel_at(&visit.downloads.at_new_folder);
    visit.session.save_files(None);
    visit.line(FileAction::Show);
    assert_eq!(visit.downloads.names(), ["Plans/ground.pdf"]);
}

#[test]
fn a_file_is_discarded_after_its_last_write() {
    let visit = Visit::start();
    visit.copy_on_desktop(&[("ground.pdf", b"door left")]);
    visit.cancel_at(&visit.downloads.at_write);
    wait_until(|| *visit.downloads.hidden.lock().unwrap() == 0);
    let too_early = &visit.downloads.is_discarded_too_early;
    assert!(!too_early.load(Ordering::SeqCst));
}

#[test]
fn no_half_file_stays_when_the_app_ends() {
    let visit = Visit::start();
    visit.copy_on_desktop(&[("ground.pdf", b"door left")]);
    visit.line(FileAction::Save);
    let downloads = visit.downloads.clone();
    downloads.at_write.shut();
    visit.session.save_files(None);
    downloads.at_write.wait_for_somebody();
    let Visit {
        desktop: _desktop,
        phone,
        session,
        ..
    } = visit;
    let ending = std::thread::spawn(move || drop((session, phone)));
    std::thread::sleep(std::time::Duration::from_millis(300));
    downloads.at_write.open();
    ending.join().unwrap();
    wait_until(|| *downloads.hidden.lock().unwrap() == 0);
    assert!(downloads.names().is_empty());
}

#[test]
fn files_of_an_older_version_go_to_the_downloads_of_the_system() {
    let folder = tempfile::tempdir().unwrap();
    let old = folder.path().join("Downloads");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("invoice.pdf"), b"12 EUR").unwrap();
    let downloads = Downloads::default();
    let _phone = Phone::in_folder("Pixel", folder, Some(&downloads));
    wait_until(|| downloads.names() == ["invoice.pdf"]);
    wait_until(|| !old.exists());
}
