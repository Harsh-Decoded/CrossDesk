//! A phone controls a computer. Files are copied on one of them and used on the other.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_app::{ChosenContents, ChosenFile, FileClipboard, NewPassword, SessionFiles, SessionNews};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{InputEvent, Platform};
use cdrp_presentation::{Access, FileAction, FileRow, Right};
use support::clipboard::Clipboard;
use support::{ALL_RIGHTS, Device, PASSWORD, Screen, Setup, eventually};
use zeroize::Zeroizing;

/// Long enough for several looks at a clipboard.
const A_WHILE: Duration = Duration::from_millis(1_500);
const FILM_BYTES: u64 = 700_000_000;

struct Visit {
    computer: Device,
    phone: Device,
    /// Of the computer.
    clipboard: Arc<Clipboard>,
    /// Of the phone. It has only text.
    phone_text: Arc<Clipboard>,
    session: ViewerSession,
    files: SessionFiles,
    screen: Arc<Screen>,
}

/// A file on the phone, and what happened to it.
struct Photo {
    contents: Mutex<Option<Vec<u8>>>,
    is_released: Arc<AtomicBool>,
}

impl ChosenContents for Photo {
    fn read(&self, start: u64, length: u32) -> Option<Vec<u8>> {
        let contents = self.contents.lock().unwrap();
        let bytes = contents.as_ref()?.iter().skip(start as usize);
        Some(bytes.take(length as usize).copied().collect())
    }
}

impl Drop for Photo {
    fn drop(&mut self) {
        self.is_released.store(true, Ordering::SeqCst);
    }
}

fn photo(name: &str, bytes: usize) -> (ChosenFile, Arc<AtomicBool>) {
    let is_released = Arc::new(AtomicBool::new(false));
    let file = ChosenFile {
        name: name.to_owned(),
        size: bytes as u64,
        modified: Some(1_797_000_000),
        contents: Arc::new(Photo {
            contents: Mutex::new(Some(vec![7; bytes])),
            is_released: is_released.clone(),
        }),
    };
    (file, is_released)
}

/// It was deleted after the person chose it.
fn deleted_photo(name: &str) -> ChosenFile {
    ChosenFile {
        name: name.to_owned(),
        size: 10,
        modified: None,
        contents: Arc::new(Photo {
            contents: Mutex::new(None),
            is_released: Arc::default(),
        }),
    }
}

impl Visit {
    async fn start() -> Self {
        Self::with(true).await
    }

    /// `can_paste`: not every computer can have files of others on its clipboard.
    async fn with(can_paste: bool) -> Self {
        let clipboard = Arc::new(Clipboard::default());
        let phone_text = Arc::new(Clipboard::default());
        let file_clipboard = if can_paste {
            FileClipboard::System(clipboard.clone())
        } else {
            FileClipboard::None
        };
        let computer = Device::with(
            "Front desk PC",
            Setup {
                clipboard: Some(clipboard.clone()),
                file_clipboard,
                ..Setup::default()
            },
        );
        let phone = Device::with(
            "Ana's phone",
            Setup {
                clipboard: Some(phone_text.clone()),
                file_clipboard: FileClipboard::Phone,
                platform: Platform::Android,
                ..Setup::default()
            },
        );
        let password = NewPassword {
            password: Zeroizing::new(PASSWORD.to_owned()),
            rights: ALL_RIGHTS,
        };
        computer
            .app
            .set_access(Access::OnlyPassword, Some(password))
            .unwrap();
        let (connected, screen) = phone.connect(&computer.address(), Some(PASSWORD)).await;
        let connected = connected.unwrap();
        eventually(|| !computer.overview().people.persons.is_empty()).await;
        // What was on a clipboard before is not shared.
        tokio::time::sleep(A_WHILE).await;
        Self {
            computer,
            phone,
            clipboard,
            phone_text,
            session: connected.session,
            files: connected.files.expect("a phone has buttons for files"),
            screen,
        }
    }

    /// The lines on the phone.
    fn rows(&self) -> Vec<FileRow> {
        self.phone.overview().files
    }

    fn names(&self) -> Vec<String> {
        self.rows().into_iter().map(|row| row.name).collect()
    }

    /// Waits for the only line on the phone to say this.
    async fn line(&self, name: &str) -> FileRow {
        eventually(|| self.names() == [name]).await;
        self.rows().remove(0)
    }

    async fn no_line(&self) {
        eventually(|| self.rows().is_empty()).await;
    }

    /// Writes files on the computer and copies them there. Returns where they are.
    fn copy_on_computer(&self, files: &[(&str, &[u8])]) -> PathBuf {
        let folder = self.computer.folder.path().join("Site 14");
        let mut paths = Vec::new();
        for (name, contents) in files {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, contents).unwrap();
            let copied = folder.join(Path::new(name).components().next().unwrap());
            if !paths.contains(&copied) {
                paths.push(copied);
            }
        }
        self.clipboard.copy(paths);
        folder
    }

    fn copy_a_film(&self) {
        let film = self.computer.folder.path().join("film.mkv");
        let file = std::fs::File::create(&film).unwrap();
        file.set_len(FILM_BYTES).unwrap();
        self.clipboard.copy(vec![film]);
    }

    async fn chosen(&self, files: Vec<ChosenFile>) {
        let names: Vec<_> = files.iter().map(|file| file.name.clone()).collect();
        self.files.offer(files);
        eventually(|| self.clipboard.offered() == names).await;
    }

    /// Everything in the folder for received files on the phone, without half files.
    fn on_phone(&self) -> Vec<String> {
        let downloads = self.phone.folder.path().join("Downloads");
        let mut found = Vec::new();
        collect(&downloads, "", &mut found);
        found.sort();
        found
    }

    async fn moving(&self) {
        let is_moving = |row: &FileRow| row.busy && row.percent > 0;
        eventually(|| self.rows().iter().any(is_moving)).await;
    }

    fn person(&self) -> String {
        self.computer.overview().people.persons.remove(0).session_id
    }
}

fn collect(folder: &Path, before: &str, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = format!("{before}{}", entry.file_name().display());
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{name}/"), found);
        } else {
            found.push(name);
        }
    }
}

/// The places of the keys that were pressed, not those that were released.
fn pressed(device: &Device) -> Vec<u16> {
    let input = device.input.0.lock().unwrap();
    let keys = input.iter().filter_map(|event| match event {
        InputEvent::Key {
            code,
            pressed: true,
        } => Some(code.evdev()),
        _ => None,
    });
    keys.collect()
}

// ---------------------------------------------------------------- from the phone

#[tokio::test(flavor = "multi_thread")]
async fn chosen_files_are_pasted_with_a_button() {
    let visit = Visit::start().await;
    let (gate, _) = photo("site-gate.jpg", 400_000);
    let (roof, _) = photo("site-roof.jpg", 5);
    visit.files.paste();
    assert!(visit.files.can_offer());
    visit.chosen(vec![gate, roof]).await;
    let line = visit.line("2 files are ready").await;
    assert_eq!(line.note, "Open a folder on Front desk PC, then tap Paste.");
    assert!(pressed(&visit.computer).is_empty(), "nothing was chosen");

    // A double tap is one tap.
    visit.files.paste();
    visit.files.paste();
    eventually(|| pressed(&visit.computer) == [29, 47]).await;
    let pasted = visit.clipboard.paste().await.unwrap();
    assert_eq!(pasted, [vec![7; 400_000], vec![7; 5]]);
    visit.no_line().await;
    // Without the line, nobody knows that another tap would paste them again.
    eventually(|| visit.clipboard.other_ones().is_none()).await;

    let told = visit.phone.told.files.lock().unwrap();
    let on_the_way: Vec<_> = told.iter().filter(|row| row.busy).collect();
    assert_eq!(on_the_way[0].name, "site-gate.jpg and 1 more");
    assert!(on_the_way[0].note.starts_with("Sending, "));
    assert_eq!(on_the_way[0].action, FileAction::Cancel);
    assert!(told.iter().all(|row| row.id == line.id), "it is one line");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_cancel_chosen_files_can_be_pasted_again() {
    let visit = Visit::start().await;
    let size = 60_000_000;
    visit.chosen(vec![photo("site-walk.mp4", size).0]).await;
    let line = visit.line("1 file is ready").await;
    let clipboard = visit.clipboard.clone();
    let pasting = tokio::spawn(async move { clipboard.paste().await });
    visit.moving().await;
    assert!(visit.files.stop(&line.id));
    assert!(pasting.await.unwrap().is_err());
    let again = visit.line("1 file is ready").await;
    assert_eq!(again.id, line.id);

    tokio::time::sleep(A_WHILE).await;
    let pasted = visit.clipboard.paste().await.unwrap();
    assert_eq!(pasted[0].len(), size);
    visit.no_line().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cross_takes_chosen_files_back() {
    let visit = Visit::start().await;
    let (photo, is_released) = photo("site-gate.jpg", 5);
    visit.chosen(vec![photo]).await;
    let line = visit.line("1 file is ready").await;
    assert!(visit.files.close(&line.id));
    visit.no_line().await;
    eventually(|| visit.clipboard.other_ones().is_none()).await;
    eventually(|| is_released.load(Ordering::SeqCst)).await;
    assert!(!visit.files.close(&line.id));
}

#[tokio::test(flavor = "multi_thread")]
async fn whatever_is_copied_last_wins() {
    let visit = Visit::start().await;
    visit.chosen(vec![photo("one.jpg", 5).0]).await;
    visit.chosen(vec![photo("two.jpg", 5).0]).await;
    visit.line("1 file is ready").await;

    visit.clipboard.copy_text("+49 30 901820");
    visit.no_line().await;
    eventually(|| visit.phone_text.text().is_some()).await;

    visit.chosen(vec![photo("three.jpg", 5).0]).await;
    visit.copy_on_computer(&[("contract.pdf", b"yes")]);
    visit.line("1 file copied").await;

    // On the clipboard of the computer, the files of the phone take the place of its own.
    visit.chosen(vec![photo("four.jpg", 5).0]).await;
    visit.line("1 file is ready").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_file_that_is_gone_has_a_name() {
    let visit = Visit::start().await;
    let files = vec![photo("gate.jpg", 5).0, deleted_photo("site-walk.mp4")];
    visit.chosen(files).await;
    assert!(visit.clipboard.paste().await.is_err());
    let line = visit.line("Not all files arrived").await;
    assert_eq!(
        line.note,
        "site-walk.mp4 cannot be read. Choose the files again."
    );
    assert_eq!((line.action, line.problem), (FileAction::Close, true));
}

// ---------------------------------------------------------------- from the computer

#[tokio::test(flavor = "multi_thread")]
async fn copied_files_are_saved_with_a_button() {
    let visit = Visit::start().await;
    visit.copy_on_computer(&[
        ("contract.pdf", b"yes"),
        ("Plans/ground.pdf", b"door left"),
        ("Plans/Old/ground.pdf", b""),
    ]);
    let line = visit.line("3 files copied").await;
    assert_eq!(line.note, "On Front desk PC, 12 bytes");
    assert!(visit.on_phone().is_empty(), "nobody tapped Save");

    visit.files.save(Some(12));
    let saved = visit.line("contract.pdf and 1 more").await;
    eventually(|| visit.rows()[0].action == FileAction::Show).await;
    let paths = visit.rows().remove(0).paths;
    let downloads = visit.phone.folder.path().join("Downloads");
    let expected = ["contract.pdf", "Plans"].map(|name| downloads.join(name));
    assert_eq!(
        paths.iter().map(PathBuf::from).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        visit.on_phone(),
        ["Plans/Old/ground.pdf", "Plans/ground.pdf", "contract.pdf"]
    );
    let last = || visit.computer.overview().activity.rows.remove(0).summary;
    eventually(|| last() == "Files sent, 3 files, 12 bytes").await;
    let plan = std::fs::read(downloads.join("Plans/ground.pdf")).unwrap();
    assert_eq!(plan, b"door left");

    assert_eq!(saved.id, line.id);
    assert!(!visit.files.close(&line.id), "the app closes this one");
    visit.phone.app.close_file(&line.id);
    assert!(visit.rows().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn after_cancel_copied_files_can_be_saved_again() {
    let visit = Visit::start().await;
    visit.copy_a_film();
    let line = visit.line("1 file copied").await;
    // One tap directly after the other, as fast as nobody can.
    for _ in 0..2 {
        visit.files.save(None);
        visit.moving().await;
        assert!(visit.files.stop(&line.id));
        eventually(|| visit.rows()[0].name == "1 file copied").await;
    }
    eventually(|| visit.on_phone().is_empty()).await;
    tokio::time::sleep(A_WHILE).await;
    assert_eq!(visit.line("1 file copied").await.id, line.id);

    let film = visit.computer.folder.path().join("film.mkv");
    std::fs::File::create(&film).unwrap().set_len(5).unwrap();
    visit.clipboard.copy(vec![film]);
    eventually(|| visit.rows()[0].note == "On Front desk PC, 5 bytes").await;
    visit.files.save(None);
    eventually(|| visit.rows()[0].action == FileAction::Show).await;
    assert_eq!(visit.on_phone(), ["film.mkv"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_copy_replaces_the_line_that_waits() {
    let visit = Visit::start().await;
    visit.copy_on_computer(&[("a.pdf", b"a"), ("b.pdf", b"b")]);
    let first = visit.line("2 files copied").await;
    visit.copy_on_computer(&[("c.pdf", b"c")]);
    assert_ne!(visit.line("1 file copied").await.id, first.id);
    visit.clipboard.copy_text("something else");
    visit.no_line().await;
    visit.files.save(None);
    tokio::time::sleep(A_WHILE).await;
    assert!(visit.on_phone().is_empty() && visit.rows().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn files_that_do_not_fit_are_not_sent() {
    let visit = Visit::start().await;
    visit.copy_on_computer(&[("a.pdf", b"four"), ("b.pdf", b"four")]);
    visit.line("2 files copied").await;
    visit.files.save(Some(7));
    let line = visit.line("Files were not saved").await;
    assert_eq!(
        line.note,
        "They need 8 bytes. Only 7 bytes are free here. Make room first."
    );
    assert_eq!(line.action, FileAction::Close);
    assert!(visit.on_phone().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_was_changed_can_be_saved_with_another_tap() {
    let visit = Visit::start().await;
    let folder = visit.copy_on_computer(&[("a.pdf", b"a"), ("list.txt", b"old")]);
    visit.line("2 files copied").await;
    std::fs::write(folder.join("list.txt"), b"newer").unwrap();
    visit.files.save(None);
    let line = visit.line("Not all files arrived").await;
    assert_eq!(
        line.note,
        "A file was changed on Front desk PC. Tap Save again."
    );
    assert_eq!(line.action, FileAction::Save);
    assert_eq!(visit.on_phone(), ["a.pdf"]);

    tokio::time::sleep(A_WHILE).await;
    visit.files.save(None);
    visit.line("a.pdf and 1 more").await;
    eventually(|| visit.rows()[0].action == FileAction::Show).await;
    assert_eq!(visit.on_phone(), ["a.pdf", "list.txt"]);
}

// ---------------------------------------------------------------- it is not possible

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_right_takes_waiting_files_back() {
    let visit = Visit::start().await;
    visit.chosen(vec![photo("one.jpg", 5).0]).await;
    let host = &visit.computer.app;
    host.allow(&visit.person(), Right::Files, false).unwrap();
    visit.no_line().await;
    eventually(|| visit.clipboard.other_ones().is_none()).await;

    assert!(!visit.files.can_offer());
    let line = visit.line("Files were not pasted").await;
    assert_eq!(
        line.note,
        "Front desk PC does not allow files. Someone there can change that."
    );

    host.allow(&visit.person(), Right::Files, true).unwrap();
    visit.no_line().await;
    tokio::time::sleep(A_WHILE).await;
    visit.chosen(vec![photo("two.jpg", 5).0]).await;
    visit.line("1 file is ready").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn who_only_watches_cannot_choose_files() {
    let visit = Visit::start().await;
    let host = &visit.computer.app;
    host.allow(&visit.person(), Right::Control, false).unwrap();
    eventually(|| !visit.files.can_offer()).await;
    let line = visit.line("Files were not pasted").await;
    assert_eq!(
        line.note,
        "Front desk PC does not let you control it. Someone there can change that."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_computer_does_not_give_files() {
    let visit = Visit::start().await;
    visit.copy_on_computer(&[("a.pdf", b"a")]);
    let line = visit.line("1 file copied").await;
    visit.clipboard.lock(true);
    visit.files.save(None);
    let locked = visit.line("The file did not arrive").await;
    assert_eq!(
        locked.note,
        "Front desk PC does not give it now. Unlock it, then tap Save again."
    );
    visit.clipboard.lock(false);
    visit.files.save(None);
    eventually(|| visit.rows()[0].action == FileAction::Show).await;
    assert_eq!(visit.rows()[0].id, line.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_at_the_computer_can_stop_files_that_are_saved() {
    let visit = Visit::start().await;
    visit.copy_a_film();
    visit.line("1 file copied").await;
    visit.files.save(None);
    visit.moving().await;
    let going_out = visit.computer.overview().files.remove(0);
    visit.computer.app.stop_file(&going_out.id);
    let line = visit.line("The file did not arrive").await;
    assert_eq!(line.note, "It was stopped on Front desk PC.");
    assert_eq!(line.action, FileAction::Save);
    eventually(|| visit.on_phone().is_empty()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_right_stops_files_that_are_saved() {
    let visit = Visit::start().await;
    visit.copy_a_film();
    visit.line("1 file copied").await;
    visit.files.save(None);
    visit.moving().await;
    let host = &visit.computer.app;
    host.allow(&visit.person(), Right::Files, false).unwrap();
    // The files can stop a moment before the phone hears why.
    let note = "Front desk PC does not allow files. Someone there can change that.";
    eventually(|| visit.rows()[0].note == note).await;
    let line = visit.line("The file did not arrive").await;
    assert_eq!(line.action, FileAction::Close);
    eventually(|| visit.on_phone().is_empty()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_switch_of_the_clipboard_is_for_files_too() {
    let visit = Visit::start().await;
    visit.chosen(vec![photo("one.jpg", 5).0]).await;
    visit.files.share_clipboard(false);
    visit.no_line().await;
    visit.files.offer(vec![photo("two.jpg", 5).0]);
    let line = visit.line("Files were not pasted").await;
    assert_eq!(line.note, "Switch on “Share the clipboard” first.");
    eventually(|| visit.clipboard.other_ones().is_none()).await;
    visit.files.share_clipboard(true);
    visit.no_line().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_computer_that_cannot_take_files_says_so_before_somebody_chooses() {
    let visit = Visit::with(false).await;
    assert!(!visit.files.can_offer());
    let line = visit.line("Files were not pasted").await;
    assert_eq!(line.note, "Front desk PC cannot take pasted files.");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_stays_when_the_visit_ends() {
    let visit = Visit::start().await;
    let (photo, is_released) = photo("one.jpg", 5);
    visit.chosen(vec![photo]).await;
    visit.session.disconnect();
    let has_ended = || {
        let news = visit.screen.news.lock().unwrap();
        news.iter()
            .any(|news| matches!(news, SessionNews::Ended(_)))
    };
    eventually(has_ended).await;
    assert!(visit.rows().is_empty());
    eventually(|| visit.clipboard.other_ones().is_none()).await;
    // The page about the end can stay open for long, and with it the session.
    eventually(|| is_released.load(Ordering::SeqCst)).await;
    visit.files.offer(vec![deleted_photo("two.jpg")]);
    assert!(visit.rows().is_empty());
}
