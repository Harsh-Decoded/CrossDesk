use std::fs;

use cdrp_domain::copied_files::{BadList, EntryKind, MAX_COPIED_ENTRIES};

use super::*;

#[test]
fn lists_everything_in_the_folders() {
    let disk = Disk::new();
    let plans = disk.folder("Plans");
    disk.folder("Plans/old");
    disk.folder("Plans/empty");
    disk.file("Plans/old/roof.pdf", "roof");
    disk.file("Plans/ground.pdf", "");
    disk.file("Plans/Größe & Bericht #1 50%.txt", "123");
    let letter = disk.file("letter.txt", "Dear all");

    let files = list(&[&letter, &plans]).unwrap();
    let expected = [
        "letter.txt",
        "Plans",
        "Plans/Größe & Bericht #1 50%.txt",
        "Plans/empty",
        "Plans/ground.pdf",
        "Plans/old",
        "Plans/old/roof.pdf",
    ];
    assert_eq!(names(&files), expected);

    let list = files.list();
    let sizes: Vec<_> = (0..7).map(|place| list.file_size(place)).collect();
    let expected = [Some(8), None, Some(3), None, Some(0), None, Some(4)];
    assert_eq!(sizes, expected);
    assert_eq!(list.entries()[1].kind, EntryKind::Folder);
}

#[test]
fn a_list_knows_when_a_file_was_changed_last() {
    let disk = Disk::new();
    let path = disk.file("a.txt", "a");
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(time).unwrap();
    let files = list(&[path]).unwrap();
    assert_eq!(files.list().entries()[0].modified, Some(1_700_000_000));
}

#[test]
fn names_that_begin_with_a_dot_stay_as_they_are() {
    let disk = Disk::new();
    let folder = disk.folder(".config");
    disk.file(".config/.profile", "");
    let files = list(&[folder]).unwrap();
    assert_eq!(names(&files), [".config", ".config/.profile"]);
}

#[test]
fn the_same_name_from_two_folders_is_listed_twice() {
    let disk = Disk::new();
    let (one, two) = (disk.folder("one"), disk.folder("two"));
    disk.file("one/a.txt", "1");
    disk.file("two/a.txt", "22");
    let files = list(&[one.join("a.txt"), two.join("a.txt")]).unwrap();
    assert_eq!(names(&files), ["a.txt", "a.txt"]);
    assert_eq!(files.list().file_size(0), Some(1));
    assert_eq!(files.list().file_size(1), Some(2));
}

#[test]
fn a_link_to_a_file_is_left_out() {
    let disk = Disk::new();
    let folder = disk.folder("Plans");
    let secret = disk.file("secret.txt", "secret");
    let copied_itself = disk.at("copied itself");
    if !link_to_file(&secret, &disk.at("Plans/link.txt")) {
        return;
    }
    link_to_file(&secret, &copied_itself);
    let files = list(&[&folder, &copied_itself]).unwrap();
    assert_eq!(names(&files), ["Plans"]);
}

#[test]
fn a_link_to_a_folder_is_left_out() {
    let disk = Disk::new();
    let folder = disk.folder("Plans");
    let elsewhere = disk.folder("elsewhere");
    disk.file("elsewhere/secret.txt", "secret");
    let copied_itself = disk.at("copied itself");
    link_to_folder(&elsewhere, &disk.at("Plans/link"));
    link_to_folder(&elsewhere, &copied_itself);
    // With a slash at the end, the system would look at the folder behind the link.
    let with_a_slash = disk.at("copied itself/");
    assert!(with_a_slash.is_dir());
    let files = list(&[folder, copied_itself, with_a_slash]).unwrap();
    assert_eq!(names(&files), ["Plans"]);
}

#[test]
fn links_in_a_circle_end() {
    let disk = Disk::new();
    let outer = disk.folder("outer");
    let inner = disk.folder("outer/inner");
    link_to_folder(&outer, &inner.join("back"));
    let files = list(&[outer]).unwrap();
    assert_eq!(names(&files), ["outer", "outer/inner"]);
}

#[test]
fn what_is_gone_is_left_out() {
    let disk = Disk::new();
    let there = disk.file("there.txt", "");
    let files = list(&[disk.at("gone.txt"), there]).unwrap();
    assert_eq!(names(&files), ["there.txt"]);
}

#[test]
fn nothing_left_is_not_a_list() {
    let disk = Disk::new();
    let root = if cfg!(windows) { "C:\\" } else { "/" };
    for nothing in [disk.at("gone.txt"), root.into(), disk.at("..")] {
        assert_eq!(list(&[nothing]).err(), Some(ListError::Nothing));
    }
    assert_eq!(list::<PathBuf>(&[]).err(), Some(ListError::Nothing));
}

#[test]
fn a_copy_has_a_limit() {
    let disk = Disk::new();
    let folder = disk.folder("many");
    for number in 1..MAX_COPIED_ENTRIES {
        disk.file(&format!("many/{number}"), "");
    }
    let files = list(&[&folder]).unwrap();
    assert_eq!(files.list().entries().len(), MAX_COPIED_ENTRIES);

    disk.file("many/one more", "");
    let too_many = ListError::Bad(BadList::TooMany);
    assert_eq!(list(&[&folder]).err(), Some(too_many));
}

#[cfg(unix)]
mod unix {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    use super::*;

    #[test]
    fn pipes_and_sockets_are_left_out() {
        let disk = Disk::new();
        let folder = disk.folder("Plans");
        make_pipe(&disk.at("Plans/pipe"));
        let _socket = UnixListener::bind(disk.at("Plans/socket")).unwrap();
        let device = PathBuf::from("/dev/null");
        let files = list(&[folder, disk.at("Plans/pipe"), device]).unwrap();
        assert_eq!(names(&files), ["Plans"]);
    }

    #[test]
    fn names_that_are_not_text_are_made_readable() {
        let disk = Disk::new();
        let folder = disk.folder("Plans");
        fs::write(folder.join(OsStr::from_bytes(b"gr\xf6\xdfe.txt")), "").unwrap();
        let files = list(&[folder]).unwrap();
        assert_eq!(names(&files), ["Plans", "Plans/gr\u{fffd}\u{fffd}e.txt"]);
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_told() {
        let disk = Disk::new();
        let folder = disk.folder("closed");
        disk.file("closed/a.txt", "");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
        // The administrator can read everything.
        let is_administrator = fs::read_dir(&folder).is_ok();
        let error = list(&[&folder]).err();
        // Otherwise it cannot be removed after the test.
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        if !is_administrator {
            assert_eq!(error, Some(ListError::Unreadable));
        }
    }
}
