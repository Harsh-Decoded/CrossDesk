//! Files of another device on the clipboard of Windows, pasted by another program.
//!
//! The other program is this one, started again: see `another_program`. Also runs under Wine.
#![cfg(target_os = "windows")]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    unsafe_code
)]

mod another_program;
mod fake_files;
mod file_manager;
mod log;
mod report;
mod same_copy;

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use cdrp_application::ports::{ClipboardPort, CopiedFileError, CopiedHere, FileClipboardPort};
use cdrp_platform::file_clipboard;
use tokio::runtime::Runtime;
use windows::Win32::Foundation::{
    ERROR_CONNECTION_ABORTED, ERROR_FILE_INVALID, ERROR_READ_FAULT, HWND,
};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::{HRESULT, w};

use another_program::{Job, once_it_is_free, start};
use fake_files::{Content, FakeFiles, MODIFIED, file, folder};
use log::logged_by;

/// The other program did its job.
const DONE: HRESULT = HRESULT(0);

/// More than one piece on its way, and more than one read.
const BIG: usize = 3 * 1024 * 1024 + 5;

/// One for the whole program, as in the app. A test has it for itself.
struct Computer {
    clipboard: Arc<dyn FileClipboardPort>,
    _alone: MutexGuard<'static, ()>,
}

impl Computer {
    fn new() -> Self {
        static ALONE: Mutex<()> = Mutex::new(());
        static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());
        static CLIPBOARD: LazyLock<Arc<dyn FileClipboardPort>> =
            LazyLock::new(|| file_clipboard(RUNTIME.handle().clone()).unwrap());
        Self {
            _alone: ALONE.lock().unwrap_or_else(PoisonError::into_inner),
            clipboard: Arc::clone(&CLIPBOARD),
        }
    }

    fn copied_here(&self) -> Option<CopiedHere> {
        once_it_is_free(|| self.clipboard.copied_here())
    }
}

fn read_text(text: &dyn ClipboardPort) -> Option<String> {
    once_it_is_free(|| text.read_text())
}

fn write_text(text: &dyn ClipboardPort) {
    once_it_is_free(|| text.write_text("a note"));
}

/// Windows keeps programs apart by their windows.
fn window() -> HWND {
    let (extra, kind, style) = (WINDOW_EX_STYLE(0), w!("STATIC"), WINDOW_STYLE(0));
    let parent = Some(HWND_MESSAGE);
    let window = unsafe {
        CreateWindowExW(
            extra, kind, None, style, 0, 0, 0, 0, parent, None, None, None,
        )
    };
    window.unwrap()
}

fn paste_into(folder: &Path) -> HRESULT {
    start(Job::PasteInto, &[folder]).result()
}

/// Whether another program finds files that it can paste.
fn others_see_files() -> bool {
    let result = start(Job::Look, &[]).result();
    assert!(result == DONE || result.is_err(), "{result:?}");
    result == DONE
}

#[test]
fn a_folder_and_files_arrive_as_they_were() {
    let computer = Computer::new();
    let files = FakeFiles::new(vec![
        folder("Plans", None),
        folder("old", Some(0)),
        file("Größe ☃.bin", Some(1), Content::Good(BIG)),
        folder("empty", None),
        file("nothing.txt", None, Content::Good(0)),
        file("notes.txt", None, Content::Good(11)),
    ]);
    let offered = computer.clipboard.offer(files.clone()).unwrap();
    assert_eq!(computer.copied_here(), None);
    assert!(others_see_files());
    assert_eq!(files.opened(), 0);

    let here = tempfile::tempdir().unwrap();
    assert_eq!(paste_into(here.path()), DONE);
    let read = |path: &str| std::fs::read(here.path().join(path)).unwrap();
    assert!(read("Plans\\old\\Größe ☃.bin") == files.content(2));
    assert_eq!(read("nothing.txt"), b"");
    assert_eq!(read("notes.txt"), files.content(5));
    assert!(here.path().join("empty").is_dir());
    let notes = std::fs::metadata(here.path().join("notes.txt")).unwrap();
    let modified = UNIX_EPOCH + Duration::from_secs(MODIFIED);
    assert_eq!(notes.modified().unwrap(), modified);

    drop(offered);
    assert!(!others_see_files());
}

#[test]
fn a_file_that_breaks_off_is_an_error() {
    let computer = Computer::new();
    let breaks = Content::Fails(BIG, CopiedFileError::Unreadable);
    let files = FakeFiles::new(vec![file("a.bin", None, breaks)]);
    let _offered = computer.clipboard.offer(files).unwrap();
    let here = tempfile::tempdir().unwrap();
    assert_eq!(paste_into(here.path()), ERROR_READ_FAULT.to_hresult());
}

#[test]
fn an_empty_file_that_is_not_empty_any_more_is_an_error() {
    let computer = Computer::new();
    let changed = Content::Fails(0, CopiedFileError::Changed);
    let files = FakeFiles::new(vec![file("a.txt", None, changed)]);
    let _offered = computer.clipboard.offer(files.clone()).unwrap();
    let here = tempfile::tempdir().unwrap();
    assert_eq!(paste_into(here.path()), ERROR_FILE_INVALID.to_hresult());
    assert_eq!(files.opened(), 1);
}

#[test]
fn dropping_the_offer_ends_a_paste_that_waits() {
    let computer = Computer::new();
    let files = FakeFiles::new(vec![file("a.bin", None, Content::Waits(BIG))]);
    let offered = computer.clipboard.offer(files.clone()).unwrap();
    let here = tempfile::tempdir().unwrap();
    let paste = start(Job::PasteInto, &[here.path()]);
    files.until_somebody_waits();
    drop(offered);
    assert_eq!(paste.result(), ERROR_CONNECTION_ABORTED.to_hresult());
}

#[test]
fn a_paste_goes_on_after_the_files_left_the_clipboard() {
    let computer = Computer::new();
    let files = FakeFiles::new(vec![
        file("a.bin", None, Content::Waits(BIG)),
        file("b.txt", None, Content::Good(11)),
    ]);
    let offered = computer.clipboard.offer(files.clone()).unwrap();
    let here = tempfile::tempdir().unwrap();
    let paste = start(Job::PasteInto, &[here.path()]);
    files.until_somebody_waits();

    assert!(offered.is_on_clipboard());
    offered.withdraw();
    assert!(!offered.is_on_clipboard());
    assert!(!others_see_files());

    files.go_on();
    assert_eq!(paste.result(), DONE);
    assert!(std::fs::read(here.path().join("a.bin")).unwrap() == files.content(0));
    assert_eq!(
        std::fs::read(here.path().join("b.txt")).unwrap(),
        files.content(1)
    );
}

#[test]
fn an_old_offer_does_not_take_a_new_one_off() {
    let computer = Computer::new();
    let one = |name| FakeFiles::new(vec![file(name, None, Content::Good(11))]);
    let old = computer.clipboard.offer(one("old.txt")).unwrap();
    let new = computer.clipboard.offer(one("new.txt")).unwrap();
    assert!(new.is_on_clipboard() && !old.is_on_clipboard());
    drop(old);
    let here = tempfile::tempdir().unwrap();
    assert_eq!(paste_into(here.path()), DONE);
    assert!(here.path().join("new.txt").is_file());
    assert!(!here.path().join("old.txt").exists());
    drop(new);
}

#[test]
fn text_replaces_the_files_and_stays() {
    let computer = Computer::new();
    let text = cdrp_platform::clipboard().unwrap();
    let files = FakeFiles::new(vec![file("a.txt", None, Content::Good(11))]);
    let offered = computer.clipboard.offer(files).unwrap();
    assert_eq!(read_text(&*text), None);

    write_text(&*text);
    assert!(!offered.is_on_clipboard());
    drop(offered);
    assert!(!others_see_files());
    assert_eq!(read_text(&*text).as_deref(), Some("a note"));
}

#[test]
fn nothing_to_offer_leaves_the_clipboard_alone() {
    let computer = Computer::new();
    let text = cdrp_platform::clipboard().unwrap();
    write_text(&*text);
    let files = FakeFiles::new(vec![file("C:evil.txt", None, Content::Good(11))]);
    assert!(computer.clipboard.offer(files).is_err());
    assert_eq!(read_text(&*text).as_deref(), Some("a note"));
}

#[test]
fn the_log_says_how_many_files_windows_cannot_take() {
    let computer = Computer::new();
    let offer = |files| {
        let files = FakeFiles::new(files);
        logged_by(|| drop(computer.clipboard.offer(files).unwrap()))
    };
    let long = "x".repeat(255);
    let log = offer(vec![
        folder(&long, None),
        file("123", Some(0), Content::Good(1)),
        file("1234", Some(0), Content::Good(1)),
        folder("12345", Some(0)),
        file("1", Some(3), Content::Good(1)),
    ]);
    let [line] = log.as_slice() else {
        panic!("{log:?}");
    };
    assert!(line.starts_with("WARN"), "{line}");
    assert!(line.ends_with("left_out=3"), "{line}");
    assert!(!line.contains(&long) && !line.contains("123"), "{line}");

    assert_eq!(offer(vec![file("a.txt", None, Content::Good(1))]), [""; 0]);
}

#[test]
fn files_copied_in_another_program_are_found() {
    let computer = Computer::new();
    let folder = tempfile::tempdir().unwrap();
    let paths = ["Größe.txt", "b.txt"].map(|name| folder.path().join(name));
    for path in &paths {
        std::fs::write(path, "x").unwrap();
    }
    let copy = |paths: &[&Path]| {
        assert_eq!(start(Job::Copy, paths).result(), DONE);
        computer.copied_here().unwrap()
    };
    let first = copy(&[&paths[0], &paths[1]]);
    let names = |paths: &[std::path::PathBuf]| -> Vec<_> {
        let names = paths.iter().map(|path| path.file_name().unwrap());
        names.map(ToOwned::to_owned).collect()
    };
    assert_eq!(names(&first.paths), names(&paths));
    let again = computer.copied_here();
    assert_eq!(again.as_ref(), Some(&first));

    let second = copy(&[&paths[0], &paths[1]]);
    assert_eq!(second.paths, first.paths);
    assert_ne!(second.copy, first.copy);

    let text = cdrp_platform::clipboard().unwrap();
    write_text(&*text);
    assert_eq!(computer.copied_here(), None);
}

#[test]
fn a_program_that_keeps_the_clipboard_open_is_waited_for() {
    let computer = Computer::new();
    let one = |name| FakeFiles::new(vec![file(name, None, Content::Good(11))]);
    let _old = computer.clipboard.offer(one("old.txt")).unwrap();
    let (is_open, opened) = mpsc::channel();
    let busy = thread::spawn(move || {
        unsafe { OpenClipboard(Some(window())) }.unwrap();
        is_open.send(()).unwrap();
        // Long enough for some tries. Nobody can see from outside that there was one.
        thread::sleep(Duration::from_millis(300));
        // Tells the clipboard thread that its files are gone, and waits for its answer.
        unsafe { EmptyClipboard() }.unwrap();
        unsafe { CloseClipboard() }.unwrap();
    });
    opened.recv().unwrap();
    assert!(computer.clipboard.copied_here().is_err());
    let _new = computer.clipboard.offer(one("new.txt")).unwrap();
    busy.join().unwrap();
    assert!(others_see_files());
}
