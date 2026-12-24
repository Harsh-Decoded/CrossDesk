//! Which change of the clipboard is a new copy of files, and which is not.
//!
//! Files that were copied before a visit must not reach the visitor later, only because the
//! program with the files did something else with the clipboard.

use std::path::PathBuf;
use std::time::Duration;

use tempfile::TempDir;
use windows::Win32::System::DataExchange::{CloseClipboard, OpenClipboard};

use crate::another_program::{Job, once_it_is_free, start};
use crate::file_manager::FileManager;
use crate::report::report;
use crate::{Computer, DONE, window};

/// The files that were found, and how the clipboard looked then.
struct Found {
    copy: u64,
    clipboard: String,
}

fn find(computer: &Computer) -> Option<Found> {
    let copied = computer.copied_here()?;
    Some(Found {
        copy: copied.copy,
        clipboard: report(),
    })
}

fn found(computer: &Computer) -> Found {
    find(computer).unwrap_or_else(|| panic!("no files. {}", report()))
}

#[track_caller]
fn assert_same(before: &Found, now: &Found) {
    let (then, clipboard) = (&before.clipboard, &now.clipboard);
    let message = "taken for a new copy";
    assert_eq!(
        now.copy, before.copy,
        "{message}\nbefore: {then}\nnow: {clipboard}"
    );
}

#[track_caller]
fn assert_new(before: &Found, now: &Found) {
    let (then, clipboard) = (&before.clipboard, &now.clipboard);
    let message = "not taken for a new copy";
    assert_ne!(
        now.copy, before.copy,
        "{message}\nbefore: {then}\nnow: {clipboard}"
    );
}

/// The folder goes away with the first value.
fn file() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.txt");
    std::fs::write(&file, "x").unwrap();
    (folder, file)
}

#[test]
fn a_program_that_hands_its_files_over_and_ends_copies_nothing() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    let copied = found(&computer);
    manager.hand_over();
    let handed_over = found(&computer);
    assert_same(&copied, &handed_over);
    manager.close();
    assert_same(&handed_over, &found(&computer));
}

#[test]
fn a_program_that_ends_between_two_looks_copies_nothing() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    let copied = found(&computer);
    manager.hand_over();
    manager.close();
    assert_same(&copied, &found(&computer));
}

#[test]
fn a_look_that_fails_forgets_nothing() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    let copied = found(&computer);
    manager.hand_over();
    once_it_is_free(|| unsafe { OpenClipboard(Some(window())) });
    assert!(computer.clipboard.copied_here().is_err());
    unsafe { CloseClipboard() }.unwrap();
    assert_same(&copied, &found(&computer));
}

/// Otherwise its files would count as new ones when it answers again.
#[test]
fn nobody_knows_what_a_program_that_is_stuck_has_copied() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    manager.get_stuck();
    // Windows calls a program stuck after five seconds.
    std::thread::sleep(Duration::from_secs(6));
    assert!(computer.clipboard.copied_here().is_err());
    manager.go_on();
    let copied = found(&computer);
    manager.hand_over();
    manager.close();
    assert_same(&copied, &found(&computer));
}

#[test]
fn a_program_that_crashes_copies_nothing() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    let copied = found(&computer);
    manager.kill();
    // Windows may also take them off the clipboard then.
    if let Some(left) = find(&computer) {
        assert_same(&copied, &left);
    }
}

#[test]
fn a_program_that_reads_everything_copies_nothing() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    let copied = found(&computer);
    assert_eq!(start(Job::ReadEverything, &[]).result(), DONE);
    assert_same(&copied, &found(&computer));
}

#[test]
fn the_same_file_copied_again_in_its_window_is_a_new_copy() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    manager.copy();
    let first = found(&computer);
    manager.copy();
    let second = found(&computer);
    assert_new(&first, &second);
    manager.hand_over();
    assert_same(&second, &found(&computer));
    manager.copy();
    assert_new(&second, &found(&computer));
}

/// Many programs that are made with .NET do that.
#[test]
fn a_program_that_hands_over_at_once_can_copy_again() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let mut manager = FileManager::open(&file);
    let mut copy = || {
        manager.copy();
        manager.hand_over();
        found(&computer)
    };
    let (first, second) = (copy(), copy());
    assert_new(&first, &second);
    manager.close();
    assert_same(&second, &found(&computer));
}

#[test]
fn the_same_file_copied_in_another_program_is_a_new_copy() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let [mut one, mut other] = [&file, &file].map(|file| FileManager::open(file));
    one.copy();
    let first = found(&computer);
    other.copy();
    other.hand_over();
    let second = found(&computer);
    assert_new(&first, &second);
    // This one uses the clipboard without OLE.
    assert_eq!(start(Job::Copy, &[&file]).result(), DONE);
    let third = found(&computer);
    assert_new(&second, &third);
    one.copy();
    assert_new(&third, &found(&computer));
}

/// A script that copies a file does that.
#[test]
fn a_program_that_ends_at_once_makes_a_new_copy() {
    let computer = Computer::new();
    let (_folder, file) = file();
    let [mut stays_open, mut ends] = [&file, &file].map(|file| FileManager::open(file));
    stays_open.copy();
    stays_open.hand_over();
    let first = found(&computer);
    ends.copy();
    ends.hand_over();
    ends.close();
    assert_new(&first, &found(&computer));
}
