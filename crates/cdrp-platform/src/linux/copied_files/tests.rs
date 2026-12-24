//! Copying and pasting with a real X server and real mounts. Only the other device is a fake.
//!
//! `xvfb-run -a cargo test -p cdrp-platform --lib -- --ignored copied`

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use cdrp_application::ports::{CopiedHere, FileClipboardPort};
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::fake::{Content, FakeFiles, MODIFIED, Trouble};
use super::mounts::MountFolders;
use super::other_program::{copy, copy_and, keep, only_clipboard, take_clipboard};
use super::selection::{Format, Selection};
use super::{LinuxFileClipboard, uris};

const PATIENCE: Duration = Duration::from_secs(20);

struct Computer {
    clipboard: LinuxFileClipboard,
    runtime: Runtime,
    runtime_dir: TempDir,
    _alone: MutexGuard<'static, ()>,
}

impl Computer {
    fn start() -> Self {
        let alone = only_clipboard();
        // Whatever was on the clipboard is gone.
        drop(copy_here(&["/home/ana/old.txt"]));
        let (runtime, runtime_dir) = (Runtime::new().unwrap(), tempfile::tempdir().unwrap());
        Self {
            clipboard: clipboard_in(runtime_dir.path(), &runtime),
            runtime,
            runtime_dir,
            _alone: alone,
        }
    }

    fn wait_until_silent(&self, files: &FakeFiles) {
        let silent = async { tokio::time::timeout(PATIENCE, files.falls_silent()).await };
        self.runtime.block_on(silent).unwrap();
    }

    fn mounts(&self) -> Vec<PathBuf> {
        mounts_in(self.runtime_dir.path())
    }
}

fn clipboard_in(runtime_dir: &Path, runtime: &Runtime) -> LinuxFileClipboard {
    let folders = MountFolders::in_folder(runtime_dir);
    LinuxFileClipboard::new(folders, runtime.handle().clone()).unwrap()
}

fn mounts_in(runtime_dir: &Path) -> Vec<PathBuf> {
    let folders = fs::read_dir(runtime_dir.join("crossdesk")).unwrap();
    folders.map(|folder| folder.unwrap().path()).collect()
}

/// As another program sees it.
fn paths_on_clipboard() -> Vec<PathBuf> {
    let mut clipboard = arboard::Clipboard::new().unwrap();
    clipboard.get().file_list().unwrap_or_default()
}

fn only_path_on_clipboard() -> PathBuf {
    let paths = paths_on_clipboard();
    assert_eq!(paths.len(), 1);
    paths[0].clone()
}

/// Another program reads the whole file, while the test goes on. The test must not do it itself: a
/// process that waits for its own file system cannot even be killed.
fn paste(path: PathBuf) -> mpsc::Receiver<Output> {
    let (sender, pasted) = mpsc::channel();
    let mut program = Command::new("cat");
    program.arg(path).env("LC_ALL", "C");
    thread::spawn(move || sender.send(program.output().unwrap()));
    pasted
}

fn assert_input_output_error(result: io::Result<Vec<u8>>) {
    let error = result.map(|bytes| bytes.len()).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(libc::EIO), "{error}");
}

fn content(length: usize) -> Vec<u8> {
    (0..length).map(|place| (place / 251) as u8).collect()
}

/// Another program on this computer copies files.
fn copy_here(paths: &[&str]) -> Selection {
    let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let content = uris::uri_list(&paths).into_bytes();
    let name = "text/uri-list";
    Selection::take(vec![Format { name, content }]).unwrap()
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn copied_files_and_folders_can_be_read_where_the_clipboard_says() {
    let computer = Computer::start();
    let (big, small) = (content(5_000_000), content(10));
    let files = FakeFiles::new(vec![
        ("Plans", None, Content::Folder),
        ("old", Some(0), Content::Folder),
        (
            "Größe & Bericht #1 50%.txt",
            Some(1),
            Content::File(small.clone()),
        ),
        ("empty", Some(0), Content::Folder),
        ("big\n.bin", None, Content::File(big.clone())),
        ("nothing in it.txt", None, Content::File(Vec::new())),
    ]);
    let offered = computer.clipboard.offer(files.clone()).unwrap();

    let paths = paths_on_clipboard();
    let names: Vec<_> = paths.iter().map(|path| path.file_name().unwrap()).collect();
    assert_eq!(names, ["Plans", "big\n.bin", "nothing in it.txt"]);
    let [plans, big_file, empty_file] = &paths[..] else {
        panic!("not three paths");
    };
    let in_plans = fs::read_dir(plans).unwrap();
    let mut in_plans: Vec<_> = in_plans.map(|entry| entry.unwrap().file_name()).collect();
    in_plans.sort();
    assert_eq!(in_plans, ["empty", "old"]);
    assert_eq!(fs::read_dir(plans.join("empty")).unwrap().count(), 0);

    let looks = |path: &Path| {
        let looks = fs::metadata(path).unwrap();
        assert_eq!(
            looks.modified().unwrap(),
            UNIX_EPOCH + Duration::from_secs(MODIFIED)
        );
        (looks.len(), looks.permissions().mode() & 0o7777)
    };
    assert_eq!(looks(plans).1, 0o755);
    assert_eq!(looks(big_file), (5_000_000, 0o644));
    assert_eq!(files.opened(), [], "somebody only looked");

    let letter = plans.join("old").join("Größe & Bericht #1 50%.txt");
    assert_eq!(fs::read(letter).unwrap(), small);
    assert!(fs::read(big_file).unwrap() == big);
    assert!(fs::read(empty_file).unwrap().is_empty());
    // The empty one, too: only the other device knows whether it is still empty.
    let opened = [(2, 0), (4, 0), (5, 0)];
    assert_eq!(files.opened(), opened, "each file came in one go");

    drop(offered);
    assert!(paths_on_clipboard().is_empty());
    assert!(computer.mounts().is_empty());
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn nobody_can_change_what_is_shown() {
    let computer = Computer::start();
    let _offered = computer
        .clipboard
        .offer(FakeFiles::one(Content::File(content(10))))
        .unwrap();
    let path = only_path_on_clipboard();
    let read_only = Some(libc::EROFS);
    let new_file = path.with_file_name("new.txt");
    assert_eq!(fs::write(&path, "x").unwrap_err().raw_os_error(), read_only);
    let created = fs::write(new_file, "x");
    assert_eq!(created.unwrap_err().raw_os_error(), read_only);
    assert_eq!(fs::remove_file(path).unwrap_err().raw_os_error(), read_only);

    let mounts = fs::read_to_string("/proc/self/mounts").unwrap();
    let folder = computer.mounts()[0].to_str().unwrap().to_owned();
    let mount = mounts.lines().find(|line| line.contains(&folder)).unwrap();
    for option in ["ro", "nosuid", "nodev", "noexec", "noatime"] {
        assert!(
            mount.split([' ', ',']).any(|word| word == option),
            "{mount}"
        );
    }
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_copied_file_that_breaks_off_is_an_error_and_not_a_short_file() {
    let computer = Computer::start();
    let files = FakeFiles::one(Content::Trouble(
        Trouble::ErrorAt(1_234_567),
        content(5_000_000),
    ));
    let _offered = computer.clipboard.offer(files).unwrap();
    assert_input_output_error(fs::read(only_path_on_clipboard()));
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn an_empty_file_that_is_not_empty_any_more_is_an_error() {
    let computer = Computer::start();
    let files = FakeFiles::one(Content::Trouble(Trouble::ErrorAt(0), Vec::new()));
    let _offered = computer.clipboard.offer(files).unwrap();
    assert_input_output_error(fs::read(only_path_on_clipboard()));
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn ending_the_offer_ends_a_paste_of_an_empty_file_that_waits() {
    let computer = Computer::start();
    let files = FakeFiles::one(Content::Trouble(Trouble::SilenceAt(0), Vec::new()));
    let offered = computer.clipboard.offer(files.clone()).unwrap();
    let paste = paste(only_path_on_clipboard());
    computer.wait_until_silent(&files);
    drop(offered);
    let pasted = paste.recv_timeout(PATIENCE).unwrap();
    assert!(!pasted.status.success());
    assert!(computer.mounts().is_empty());
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn ending_the_offer_ends_a_paste_that_waits_for_the_other_device() {
    let computer = Computer::start();
    let files = FakeFiles::one(Content::Trouble(
        Trouble::SilenceAt(300_000),
        content(5_000_000),
    ));
    let offered = computer.clipboard.offer(files.clone()).unwrap();
    let paste = paste(only_path_on_clipboard());
    computer.wait_until_silent(&files);

    let start = Instant::now();
    drop(offered);
    let pasted = paste.recv_timeout(PATIENCE).unwrap();
    let error = String::from_utf8(pasted.stderr).unwrap();
    assert!(error.contains("Input/output error"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(computer.mounts().is_empty());
    assert_eq!(Arc::strong_count(&files), 1);
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_file_that_is_still_open_after_the_offer_cannot_be_read_on() {
    let computer = Computer::start();
    let files = FakeFiles::one(Content::File(content(5_000_000)));
    let offered = computer.clipboard.offer(files).unwrap();
    let mut file = File::open(only_path_on_clipboard()).unwrap();
    file.read_exact(&mut [0; 10]).unwrap();

    let start = Instant::now();
    drop(offered);
    assert!(start.elapsed() < Duration::from_secs(1));
    let mut rest = Vec::new();
    assert_input_output_error(file.read_to_end(&mut rest).map(|_| rest));
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_paste_goes_on_after_the_copied_files_left_the_clipboard() {
    let computer = Computer::start();
    let whole = content(5_000_000);
    let files = FakeFiles::one(Content::Trouble(Trouble::SilenceAt(300_000), whole.clone()));
    let offered = computer.clipboard.offer(files.clone()).unwrap();
    let paste = paste(only_path_on_clipboard());
    computer.wait_until_silent(&files);

    assert!(offered.is_on_clipboard());
    offered.withdraw();
    assert!(!offered.is_on_clipboard());
    assert!(paths_on_clipboard().is_empty());
    files.wake_up();
    let pasted = paste.recv_timeout(PATIENCE).unwrap();
    assert!(pasted.status.success() && pasted.stdout == whole);
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn newer_copied_files_replace_older_ones() {
    let computer = Computer::start();
    let offer = |name| {
        let files = FakeFiles::new(vec![(name, None, Content::File(name.into()))]);
        computer.clipboard.offer(files).unwrap()
    };
    let older = offer("older");
    let older_path = only_path_on_clipboard();
    let newer = offer("newer");
    let newer_path = only_path_on_clipboard();
    assert!(newer.is_on_clipboard() && !older.is_on_clipboard());
    assert_eq!(fs::read(&older_path).unwrap(), b"older");

    older.withdraw();
    assert_eq!(paths_on_clipboard(), [newer_path.as_path()]);
    drop(older);
    assert_eq!(paths_on_clipboard(), [newer_path.as_path()]);
    assert_eq!(fs::read(newer_path).unwrap(), b"newer");
    assert!(!older_path.exists());

    copy(&[("UTF8_STRING", "a note")]);
    assert!(!newer.is_on_clipboard());
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn ten_thousand_copied_files_with_long_names_fit_on_the_clipboard() {
    let computer = Computer::start();
    let names: Vec<String> = (0..10_000)
        .map(|i| format!("{i:05}{}", "ä".repeat(125)))
        .collect();
    let entries = names.iter();
    let entries = entries.map(|name| (name.as_str(), None, Content::File(vec![7])));
    let files = FakeFiles::new(entries.collect());
    let _offered = computer.clipboard.offer(files).unwrap();
    let paths = paths_on_clipboard();
    assert_eq!(paths.len(), 10_000);
    assert_eq!(fs::read(&paths[9_999]).unwrap(), [7]);
    assert_eq!(
        fs::read_dir(paths[0].parent().unwrap()).unwrap().count(),
        10_000
    );
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn every_copy_has_another_number_also_with_the_same_files() {
    let computer = Computer::start();
    let copied = || computer.clipboard.copied_here().unwrap();
    assert_eq!(copied(), None);

    let paths = ["/home/ana/Größe 50%.txt", "/home/ana/Plans"];
    let _first = copy_here(&paths);
    let one = copied().unwrap();
    assert_eq!(one.paths, paths.map(PathBuf::from));
    assert_eq!(copied().as_ref(), Some(&one), "nobody copied anything");

    let second = copy_here(&paths);
    let two = copied().unwrap();
    assert_eq!(one.paths, two.paths);
    assert_ne!(one.copy, two.copy);

    drop(second);
    assert_eq!(copied(), None);
    let content = b"a note".to_vec();
    let name = "UTF8_STRING";
    let _text = Selection::take(vec![Format { name, content }]).unwrap();
    assert_eq!(copied(), None);
}

/// Files that were copied before a visit must not reach the visitor because their program ends.
#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_clipboard_manager_that_keeps_the_files_copies_nothing() {
    let computer = Computer::start();
    let copied = || computer.clipboard.copied_here().unwrap();
    let paths = ["/home/ana/a.txt"];
    let files = [("text/uri-list", "file:///home/ana/a.txt")];

    // Many programs ask the manager to take over before they end.
    let ends_later = copy_here(&paths);
    let one = copied().unwrap();
    keep(&files);
    assert_eq!(copied().as_ref(), Some(&one));
    drop(ends_later);
    assert_eq!(copied().as_ref(), Some(&one));

    // Klipper waits until the clipboard is empty.
    for is_seen_empty in [false, true] {
        let ends = copy_here(&paths);
        let two = copied().unwrap();
        assert_ne!(two.copy, one.copy);
        drop(ends);
        if is_seen_empty {
            assert_eq!(copied(), None);
        }
        let _klipper = copy_here(&paths);
        assert_eq!(copied().as_ref(), Some(&two), "{is_seen_empty}");
    }
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn files_copied_from_the_desktop_icons_of_ubuntu_are_found() {
    let computer = Computer::start();
    for first_line in ["copy", "cut"] {
        let files = "file:///home/ana/Desktop/Gr%C3%B6%C3%9Fe%2050%25.txt\nfile:///home/ana/Plans";
        let content = format!("{first_line}\n{files}");
        copy(&[("x-special/gnome-copied-files", &content)]);
        let copied = computer.clipboard.copied_here().unwrap().unwrap();
        let paths = ["/home/ana/Desktop/Größe 50%.txt", "/home/ana/Plans"];
        assert_eq!(copied.paths, paths.map(PathBuf::from));
    }
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn copied_files_of_another_device_are_not_copied_here() {
    let computer = Computer::start();
    let copied = || computer.clipboard.copied_here().unwrap();
    let files = FakeFiles::new(vec![
        ("Plans", None, Content::Folder),
        ("a.txt", Some(0), Content::File(content(10))),
    ]);
    let _offered = computer.clipboard.offer(files).unwrap();
    let path = only_path_on_clipboard();
    assert_eq!(copied(), None);
    // Somebody looks into the folder with a file manager and copies there.
    let _copy = copy_here(&[path.join("a.txt").to_str().unwrap()]);
    assert_eq!(copied(), None);
    let _copy = copy_here(&["/home/ana/a.txt"]);
    let CopiedHere { paths, .. } = copied().unwrap();
    assert_eq!(paths, [PathBuf::from("/home/ana/a.txt")]);
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_program_that_hangs_with_copied_files_is_not_asked_for_long() {
    let computer = Computer::start();
    let _hanging = take_clipboard();
    let start = Instant::now();
    // Until then nobody knows whether it has files.
    for _ in 0..2 {
        assert!(computer.clipboard.copied_here().is_err());
    }
    assert_eq!(computer.clipboard.copied_here().unwrap(), None);
    assert!(start.elapsed() < Duration::from_secs(8));
    let start = Instant::now();
    assert_eq!(computer.clipboard.copied_here().unwrap(), None);
    assert!(start.elapsed() < Duration::from_millis(100));
}

/// A file manager that waits for a disk to wake up, for example.
#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_program_that_answers_late_has_copied_its_files_too() {
    let computer = Computer::start();
    let mut is_awake = false;
    copy_and(&[("text/uri-list", "file:///home/ana/a.txt")], move |_| {
        std::mem::replace(&mut is_awake, true)
    });
    assert!(computer.clipboard.copied_here().is_err());
    let copied = computer.clipboard.copied_here().unwrap();
    assert_eq!(copied.unwrap().paths, [PathBuf::from("/home/ana/a.txt")]);
}

fn wait_until(mut is_so: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_so() {
        assert!(start.elapsed() < PATIENCE);
        thread::sleep(Duration::from_millis(10));
    }
}

const KILLED_RUN: &str = "CROSSDESK_TEST_RUNTIME_DIR_OF_A_KILLED_RUN";

/// Not a test, but the program that the next test kills.
#[test]
#[ignore = "started by the next test"]
fn offers_copied_files_until_it_is_killed() {
    let Some(runtime_dir) = std::env::var_os(KILLED_RUN) else {
        return;
    };
    let runtime = Runtime::new().unwrap();
    let clipboard = clipboard_in(Path::new(&runtime_dir), &runtime);
    let _offered = clipboard.offer(FakeFiles::one(Content::File(content(10))));
    thread::sleep(PATIENCE);
}

#[test]
#[ignore = "needs an X server (run with xvfb-run) and FUSE"]
fn a_new_run_removes_the_copied_files_of_a_killed_one() {
    let computer = Computer::start();
    let runtime_dir = tempfile::tempdir().unwrap();
    let mut killed = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "offers_copied_files_until_it_is_killed"])
        .env(KILLED_RUN, runtime_dir.path())
        .spawn()
        .unwrap();
    wait_until(|| !paths_on_clipboard().is_empty());
    let left = mounts_in(runtime_dir.path());
    assert!(fs::metadata(&left[0]).is_ok());

    killed.kill().unwrap();
    // Nobody asked yet how it ended, so its number is still taken, as if by another program.
    wait_until(|| {
        let entries = fs::read_dir(&left[0]);
        entries.is_err_and(|error| error.kind() == io::ErrorKind::NotConnected)
    });
    let _clipboard = clipboard_in(runtime_dir.path(), &computer.runtime);
    assert!(mounts_in(runtime_dir.path()).is_empty());
    killed.wait().unwrap();
}
