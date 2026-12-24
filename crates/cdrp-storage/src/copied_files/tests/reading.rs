use std::fs::File;
use std::time::{Duration, SystemTime};

use cdrp_application::copied_files::OpenFile;
use cdrp_application::ports::{CopiedFileError, CopiedFileReader};

use super::*;

const PIECE: usize = 256 * 1024;
const LATER: Duration = Duration::from_secs(5);

/// Every byte tells where it is, more or less.
fn content(length: usize) -> Vec<u8> {
    (0..length).map(|place| (place % 251) as u8).collect()
}

async fn rest(reader: &mut Box<dyn CopiedFileReader>) -> Result<Vec<u8>, CopiedFileError> {
    let mut all = Vec::new();
    while let Some(piece) = reader.next().await? {
        assert!(!piece.is_empty() && piece.len() <= PIECE);
        all.extend(piece);
    }
    Ok(all)
}

async fn read(files: &Arc<dyn CopiedFiles>, start: u64) -> Result<Vec<u8>, CopiedFileError> {
    rest(&mut files.open(0, start).await?).await
}

/// Writes in the middle of a file as another program does. The time is set as well, because two
/// changes in the same moment have the same one.
fn overwrite(path: &Path) {
    use std::io::{Seek, SeekFrom, Write};
    let later = modified(path) + LATER;
    let mut file = File::options().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(1)).unwrap();
    file.write_all(b"new").unwrap();
    drop(file);
    set_modified(path, later);
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn set_modified(path: &Path, time: SystemTime) {
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

#[tokio::test]
async fn a_file_arrives_as_it_is() {
    for length in [1, PIECE - 1, PIECE, PIECE + 1, 3 * PIECE] {
        let disk = Disk::new();
        let files = list(&[disk.file("film.mp4", content(length))]).unwrap();
        assert!(read(&files, 0).await.unwrap() == content(length));
    }
}

#[tokio::test]
async fn an_empty_file_has_an_end_and_nothing_else() {
    let disk = Disk::new();
    let files = list(&[disk.file("empty", "")]).unwrap();
    let mut reader = files.open(0, 0).await.unwrap();
    assert_eq!(reader.next().await, Ok(None));
    assert_eq!(reader.next().await, Ok(None));
}

#[tokio::test]
async fn reading_can_start_anywhere() {
    let disk = Disk::new();
    let whole = content(PIECE + 100);
    let files = list(&[disk.file("film.mp4", &whole)]).unwrap();
    assert!(read(&files, 7).await.unwrap() == whole[7..]);
    let last = whole.len() as u64 - 1;
    assert_eq!(read(&files, last).await.unwrap(), whole[whole.len() - 1..]);
    assert_eq!(read(&files, last + 1).await.unwrap(), b"");
    assert_eq!(read(&files, last + 99).await.unwrap(), b"");
}

#[tokio::test]
async fn a_program_can_jump_about_in_a_file() {
    let disk = Disk::new();
    let whole = content(2 * PIECE + 100);
    let files = list(&[disk.file("film.mp4", &whole)]).unwrap();
    let mut open = OpenFile::new(files, 0).unwrap();
    let end = whole.len();
    for (start, length) in [(end - 5, 5), (0, PIECE + 1), (PIECE + 1, 7), (3, 2)] {
        let read = open.read(start as u64, length).await.unwrap();
        assert!(read == whole[start..start + length], "from {start}");
    }
}

#[tokio::test]
async fn only_files_of_the_list_can_be_opened() {
    let disk = Disk::new();
    let files = list(&[disk.folder("Plans")]).unwrap();
    for place in [0, 1, usize::MAX] {
        let answer = files.open(place, 0).await;
        assert_eq!(answer.err(), Some(CopiedFileError::Unreadable));
    }
}

#[tokio::test]
async fn a_file_that_is_gone_or_was_replaced_is_not_opened() {
    let disk = Disk::new();
    let path = disk.file("a.txt", "old");
    let files = list(&[&path]).unwrap();
    fs::remove_file(&path).unwrap();
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));

    fs::create_dir(&path).unwrap();
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));
}

#[tokio::test]
async fn another_file_with_the_same_name_and_size_is_not_opened() {
    let disk = Disk::new();
    let path = disk.file("a.txt", "old");
    let files = list(&[&path]).unwrap();

    let another = disk.file("another", "new");
    set_modified(&another, modified(&path) + LATER);
    fs::rename(&another, &path).unwrap();
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));
}

/// Some programs give the old time to a file that they save. Windows even gives it the old time of
/// creation, so there it cannot be told apart.
#[cfg(unix)]
#[tokio::test]
async fn another_file_with_the_same_time_is_not_opened_either() {
    let disk = Disk::new();
    let path = disk.file("a.txt", "old");
    let files = list(&[&path]).unwrap();

    let another = disk.file("another", "new");
    wait_for_a_later_moment(&another, &path);
    set_modified(&another, modified(&path));
    fs::rename(&another, &path).unwrap();
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));
}

/// The clock of a disk can stand still for some milliseconds. Nobody replaces a file as fast as a
/// test does it.
#[cfg(unix)]
fn wait_for_a_later_moment(newer: &Path, older: &Path) {
    use std::os::unix::fs::MetadataExt;
    let changed = |path| {
        let metadata = fs::metadata(path).unwrap();
        (metadata.ctime(), metadata.ctime_nsec())
    };
    while changed(newer) == changed(older) {
        fs::write(newer, "new").unwrap();
    }
}

#[tokio::test]
async fn a_link_in_place_of_the_file_is_not_followed() {
    let disk = Disk::new();
    let path = disk.file("a.txt", "text");
    let files = list(&[&path]).unwrap();
    // It even leads to the very file that was copied.
    let moved = disk.at("moved.txt");
    fs::rename(&path, &moved).unwrap();
    if !link_to_file(&moved, &path) {
        return;
    }
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));
}

/// A file that nobody reads any more is closed a moment later on another thread. Until then Windows
/// does not let its folder move.
async fn move_folder(from: &Path, to: &Path) {
    let moving = async {
        while fs::rename(from, to).is_err() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(LATER, moving).await.unwrap();
}

#[tokio::test]
async fn a_link_in_place_of_a_folder_is_not_followed() {
    let disk = Disk::new();
    let plans = disk.folder("Plans");
    disk.folder("Plans/old");
    disk.folder("Plans/old/floors");
    disk.file("Plans/old/floors/a.txt", "text");
    let files = list(&[plans]).unwrap();
    let place = files.list().entries().len() - 1;
    assert!(files.open(place, 0).await.is_ok());

    let moved = disk.at("moved");
    move_folder(&disk.at("Plans/old"), &moved).await;
    link_to_folder(&moved, &disk.at("Plans/old"));
    assert!(disk.at("Plans/old/floors/a.txt").is_file());
    let answer = files.open(place, 0).await;
    assert_eq!(answer.err(), Some(CopiedFileError::Changed));
}

#[tokio::test]
async fn a_file_that_changes_while_it_is_read_never_looks_complete() {
    let grow = |path: &Path| {
        use std::io::Write;
        let mut file = File::options().append(true).open(path).unwrap();
        file.write_all(b"more").unwrap();
    };
    let cut = |path: &Path| {
        let file = File::options().write(true).open(path).unwrap();
        file.set_len(PIECE as u64).unwrap();
    };
    let changes: [&dyn Fn(&Path); 3] = [&grow, &cut, &overwrite];
    for (number, change) in changes.iter().enumerate() {
        let disk = Disk::new();
        let path = disk.file("film.mp4", content(5 * PIECE));
        let files = list(&[&path]).unwrap();
        let mut reader = files.open(0, 0).await.unwrap();
        assert!(reader.next().await.unwrap().is_some());
        change(&path);
        let end = rest(&mut reader).await;
        assert_eq!(end, Err(CopiedFileError::Changed), "change {number}");
    }
}

#[tokio::test]
async fn a_file_that_grew_after_it_was_copied_gives_nothing() {
    let disk = Disk::new();
    let path = disk.file("log.txt", "one");
    let files = list(&[&path]).unwrap();
    fs::write(&path, "one two").unwrap();
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));
}

#[tokio::test]
async fn others_can_delete_a_file_while_it_is_read() {
    let disk = Disk::new();
    let path = disk.file("film.mp4", content(3 * PIECE));
    let files = list(&[&path]).unwrap();
    let mut reader = files.open(0, 0).await.unwrap();
    fs::remove_file(&path).unwrap();
    assert!(rest(&mut reader).await.unwrap() == content(3 * PIECE));
}

#[tokio::test]
async fn nothing_is_lost_when_somebody_stops_waiting_for_a_piece() {
    let disk = Disk::new();
    let whole = content(4 * PIECE);
    let files = list(&[disk.file("film.mp4", &whole)]).unwrap();
    let mut reader = files.open(0, 0).await.unwrap();
    let mut all = Vec::new();
    loop {
        // Asks and goes away at once.
        let waiting = tokio::time::timeout(Duration::ZERO, reader.next()).await;
        let piece = match waiting {
            Ok(piece) => piece,
            Err(_) => reader.next().await,
        };
        let Some(piece) = piece.unwrap() else { break };
        all.extend(piece);
    }
    assert!(all == whole);
}

#[cfg(unix)]
#[tokio::test]
async fn a_pipe_in_place_of_the_file_does_not_block() {
    let disk = Disk::new();
    let path = disk.file("a.txt", "text");
    let files = list(&[&path]).unwrap();
    fs::remove_file(&path).unwrap();
    make_pipe(&path);
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Changed));
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_that_must_not_be_read_says_so() {
    use std::os::unix::fs::PermissionsExt;

    let disk = Disk::new();
    let path = disk.file("closed.txt", "text");
    let files = list(&[&path]).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(&path).is_ok() {
        // The administrator can read everything.
        return;
    }
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Unreadable));
}

#[cfg(windows)]
#[tokio::test]
async fn a_file_that_a_program_keeps_for_itself_says_so() {
    use std::os::windows::fs::OpenOptionsExt;

    let disk = Disk::new();
    let path = disk.file("closed.txt", "text");
    let files = list(&[&path]).unwrap();
    let kept = File::options().read(true).share_mode(0).open(&path);
    assert_eq!(read(&files, 0).await, Err(CopiedFileError::Unreadable));
    drop(kept);
    assert_eq!(read(&files, 0).await.unwrap(), b"text");
}
