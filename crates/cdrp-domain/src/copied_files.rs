//! Files and folders that somebody copied on one device to paste them on another one.
//!
//! A list has names and sizes only. The contents are fetched when somebody pastes.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

use crate::Platform;
use crate::names::readable;
use crate::transfer::{FORBIDDEN_CHARS, WINDOWS_RESERVED};

/// Files and folders in one copy.
pub const MAX_COPIED_ENTRIES: usize = 10_000;
/// No system has longer names. 255 characters of Windows can take this many bytes.
const MAX_SENT_NAME_BYTES: usize = 255 * 3;
/// No system has larger ones.
const MAX_SIZE: u64 = i64::MAX as u64;
/// Bytes on Linux, UTF-16 units on Windows.
const MAX_LOCAL_NAME: usize = 255;
/// From the folder on where somebody pastes, in UTF-16 units. Windows has room for 260, the zero at
/// the end included.
pub const MAX_WINDOWS_PATH: usize = 259;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BadList {
    #[error("more than {MAX_COPIED_ENTRIES} files and folders")]
    TooMany,
    #[error("a name that no file can have")]
    Name,
    #[error("an entry in a folder that is not listed before it")]
    Folder,
    #[error("a size that no file can have")]
    Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Folder,
    File { size: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedEntry {
    /// Never a path.
    pub name: String,
    /// The place in the list of the folder it is in. `None` for what was copied itself.
    pub folder: Option<usize>,
    pub kind: EntryKind,
    /// Seconds since 1970.
    pub modified: Option<u64>,
}

impl CopiedEntry {
    /// Whoever collects entries checks this at once, before there are too many long names.
    pub fn check_name(&self) -> Result<(), BadList> {
        if is_name(&self.name) {
            Ok(())
        } else {
            Err(BadList::Name)
        }
    }
}

/// The rules for file names of the system where files are pasted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameRules {
    Windows,
    Unix,
}

impl NameRules {
    /// Of the system that this program runs on.
    pub const fn here() -> Self {
        Self::of(Platform::current())
    }

    pub const fn of(platform: Platform) -> Self {
        match platform {
            Platform::Windows => Self::Windows,
            _ => Self::Unix,
        }
    }
}

/// A folder always comes before what is in it, so the list has no circles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedList {
    entries: Vec<CopiedEntry>,
}

impl CopiedList {
    /// Checks a list from anywhere, also from another device.
    pub fn new(entries: Vec<CopiedEntry>) -> Result<Self, BadList> {
        if entries.len() > MAX_COPIED_ENTRIES {
            return Err(BadList::TooMany);
        }
        for (place, entry) in entries.iter().enumerate() {
            entry.check_name()?;
            if matches!(entry.kind, EntryKind::File { size } if size > MAX_SIZE) {
                return Err(BadList::Size);
            }
            let Some(folder) = entry.folder else {
                continue;
            };
            let kind = entries.get(folder).map(|folder| folder.kind);
            if folder >= place || kind != Some(EntryKind::Folder) {
                return Err(BadList::Folder);
            }
        }
        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[CopiedEntry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The size of a file, or `None` for a folder and for places that are not in the list.
    pub fn file_size(&self, place: usize) -> Option<u64> {
        match self.entries.get(place)?.kind {
            EntryKind::File { size } => Some(size),
            EntryKind::Folder => None,
        }
    }

    /// All files together.
    pub fn size(&self) -> u64 {
        let sizes = self.entries.iter().map(|entry| match entry.kind {
            EntryKind::File { size } => size,
            EntryKind::Folder => 0,
        });
        sizes.fold(0, u64::saturating_add)
    }

    /// The first thing that was copied, for a person to read, and how many more there are.
    pub fn title(&self) -> (String, usize) {
        let mut copied = self.entries.iter().filter(|entry| entry.folder.is_none());
        let first = copied.next().map(|entry| readable(&entry.name));
        (first.unwrap_or_default(), copied.count())
    }

    /// Whether both lists have the same files and folders. Their contents can have changed.
    pub fn is_same_copy(&self, other: &Self) -> bool {
        let is_folder = |entry: &CopiedEntry| entry.kind == EntryKind::Folder;
        let is_same = |(one, two): (&CopiedEntry, &CopiedEntry)| {
            one.name == two.name && one.folder == two.folder && is_folder(one) == is_folder(two)
        };
        let both = self.entries.iter().zip(&other.entries);
        self.entries.len() == other.entries.len() && both.into_iter().all(is_same)
    }

    /// The names from the outermost folder to the entry itself.
    pub fn path_of(&self, place: usize) -> Vec<&str> {
        let mut names = Vec::new();
        let mut next = Some(place);
        while let Some(entry) = next.and_then(|place| self.entries.get(place)) {
            names.push(entry.name.as_str());
            next = entry.folder;
        }
        names.reverse();
        names
    }

    /// Whether a system with these rules has room for every path in the list.
    pub fn paths_fit(&self, rules: NameRules) -> bool {
        if rules == NameRules::Unix {
            return true;
        }
        let local = self.clone().with_names_for(rules);
        let mut lengths: Vec<usize> = Vec::with_capacity(local.entries.len());
        for entry in &local.entries {
            let folder = entry.folder.and_then(|folder| lengths.get(folder));
            let before = folder.map_or(0, |folder| folder + 1);
            lengths.push(before + length(&entry.name, rules));
        }
        lengths.iter().all(|length| *length <= MAX_WINDOWS_PATH)
    }

    /// The same list with names that the system here can have, and no name twice in a folder.
    ///
    /// The places stay as they are: the other device knows its files by them.
    #[must_use]
    pub fn with_names_for(mut self, rules: NameRules) -> Self {
        let mut taken = HashSet::new();
        // Where to go on counting. A bad list can have the same name ten thousand times.
        let mut last_numbers = HashMap::new();
        for entry in &mut self.entries {
            let name = local_name(&entry.name, rules);
            let known_as = (entry.folder, comparable(&name, rules));
            let mut free = name.clone();
            if taken.contains(&known_as) {
                let number = last_numbers.entry(known_as).or_insert(1);
                while taken.contains(&(entry.folder, comparable(&free, rules))) {
                    *number += 1;
                    free = numbered(&name, *number, rules);
                }
            }
            taken.insert((entry.folder, comparable(&free, rules)));
            entry.name = free;
        }
        self
    }
}

fn is_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name.len() <= MAX_SENT_NAME_BYTES
        && !name.contains(['/', '\0'])
}

/// Changes a name as little as possible.
fn local_name(name: &str, rules: NameRules) -> String {
    let mut name = readable(name);
    if rules == NameRules::Windows {
        name = shortened(&name.replace(FORBIDDEN_CHARS, "_"), 1, rules);
        let end = name.trim_end_matches(['.', ' ']).len();
        name.truncate(end);
        let stem = name.split('.').next().unwrap_or_default();
        if WINDOWS_RESERVED.contains(&stem.trim_end().to_ascii_uppercase().as_str()) {
            name.insert(0, '_');
        }
    }
    if matches!(name.as_str(), "" | "." | "..") {
        name = "_".to_owned();
    }
    shortened(&name, 0, rules)
}

/// `report.pdf` -> `report (2).pdf`
fn numbered(name: &str, number: usize, rules: NameRules) -> String {
    let mark = format!(" ({number})");
    let short = shortened(name, mark.len(), rules);
    let (stem, extension) = split_name(&short);
    format!("{stem}{mark}{extension}")
}

/// Leaves room for `room` more, and keeps the extension if it is not all there is.
fn shortened(name: &str, room: usize, rules: NameRules) -> String {
    let limit = MAX_LOCAL_NAME.saturating_sub(room);
    if length(name, rules) <= limit {
        return name.to_owned();
    }
    let (stem, extension) = split_name(name);
    let (stem, extension) = if length(extension, rules) < limit / 2 {
        (stem, extension)
    } else {
        (name, "")
    };
    let mut stem = stem.to_owned();
    while length(&stem, rules) + length(extension, rules) > limit {
        stem.pop();
    }
    format!("{stem}{extension}")
}

/// The extension has its dot. `.profile` is a name without one.
fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

fn length(name: &str, rules: NameRules) -> usize {
    match rules {
        NameRules::Windows => name.encode_utf16().count(),
        NameRules::Unix => name.len(),
    }
}

/// On Windows `A.txt` and `a.txt` are the same file.
fn comparable(name: &str, rules: NameRules) -> String {
    match rules {
        NameRules::Windows => name.to_lowercase(),
        NameRules::Unix => name.to_owned(),
    }
}

/// How much of a list has arrived in one paste.
#[derive(Debug)]
pub struct PasteProgress {
    files: Vec<OneFile>,
    bytes_total: u64,
    bytes_done: u64,
    bytes_read: u64,
}

#[derive(Debug, Clone, Copy)]
struct OneFile {
    size: u64,
    /// Everything before this place has arrived.
    done: u64,
    /// Something of it was read, at any place.
    is_read: bool,
}

impl PasteProgress {
    pub fn new(list: &CopiedList) -> Self {
        let size = |place| list.file_size(place).unwrap_or(0);
        let files = (0..list.entries.len()).map(|place| OneFile {
            size: size(place),
            done: 0,
            is_read: false,
        });
        let files: Vec<OneFile> = files.collect();
        Self {
            bytes_total: files.iter().fold(0, |sum, f| sum.saturating_add(f.size)),
            bytes_done: 0,
            bytes_read: 0,
            files,
        }
    }

    /// Counts what is read, whether it arrives or not.
    pub fn read(&mut self, place: usize, length: u64) {
        if let Some(file) = self.files.get_mut(place) {
            file.is_read = true;
            self.bytes_read = self.bytes_read.saturating_add(length);
        }
    }

    /// `length` bytes from `start` on have arrived. What arrived before is not counted twice.
    pub fn arrived(&mut self, place: usize, start: u64, length: u64) {
        let Some(file) = self.files.get_mut(place) else {
            return;
        };
        let end = start.saturating_add(length).min(file.size);
        // Programs also look at the end of a file first. That says nothing about the rest.
        if start <= file.done && end > file.done {
            self.bytes_done = self.bytes_done.saturating_add(end - file.done);
            file.done = end;
        }
    }

    pub fn is_complete(&self) -> bool {
        self.bytes_done == self.bytes_total
    }

    pub fn has_all_of(&self, place: usize) -> bool {
        let file = self.files.get(place);
        file.is_some_and(|file| file.done == file.size)
    }

    pub const fn bytes_done(&self) -> u64 {
        self.bytes_done
    }

    pub const fn bytes_total(&self) -> u64 {
        self.bytes_total
    }

    /// Files of which anything was read. Nobody asks for an empty file, so those count only once
    /// everything else is there.
    pub fn files_read(&self, list: &CopiedList) -> usize {
        let files = self.files.iter().enumerate();
        let read = files.filter(|(place, file)| {
            file.is_read || (self.is_complete() && list.file_size(*place) == Some(0))
        });
        read.count()
    }

    /// How much was read, wherever the reading began. What was read twice cannot make it more than
    /// there is.
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read.min(self.bytes_total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn file(name: &str, folder: Option<usize>, size: u64) -> CopiedEntry {
        CopiedEntry {
            name: name.to_owned(),
            folder,
            kind: EntryKind::File { size },
            modified: None,
        }
    }

    fn folder(name: &str, folder: Option<usize>) -> CopiedEntry {
        CopiedEntry {
            kind: EntryKind::Folder,
            ..file(name, folder, 0)
        }
    }

    fn names(list: &CopiedList) -> Vec<&str> {
        let names = list.entries().iter().map(|entry| entry.name.as_str());
        names.collect()
    }

    fn pasted(names_there: &[&str], rules: NameRules) -> Vec<String> {
        let files = names_there.iter().map(|name| file(name, None, 1));
        let list = CopiedList::new(files.collect()).unwrap();
        let list = list.with_names_for(rules);
        names(&list).into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn a_name_is_never_a_path() {
        for name in ["", ".", "..", "../evil", "/etc/passwd", "a/b", "a\0b"] {
            let list = CopiedList::new(vec![file(name, None, 1)]);
            assert_eq!(list, Err(BadList::Name), "{name:?}");
        }
        let long = "a".repeat(MAX_SENT_NAME_BYTES + 1);
        assert_eq!(
            CopiedList::new(vec![file(&long, None, 1)]),
            Err(BadList::Name)
        );
    }

    #[test]
    fn a_folder_comes_before_what_is_in_it() {
        let good = vec![folder("Plans", None), file("a.txt", Some(0), 1)];
        assert!(CopiedList::new(good).is_ok());
        for bad in [
            vec![file("a.txt", Some(1), 1), folder("Plans", None)],
            vec![folder("Plans", Some(0))],
            vec![file("a.txt", None, 1), file("b.txt", Some(0), 1)],
            vec![file("a.txt", Some(9), 1)],
        ] {
            assert_eq!(CopiedList::new(bad), Err(BadList::Folder));
        }
    }

    #[test]
    fn a_copy_is_the_same_as_long_as_the_names_are() {
        let list = |entries| CopiedList::new(entries).unwrap();
        let plans = list(vec![folder("Plans", None), file("a.txt", Some(0), 1)]);
        let changed = list(vec![folder("Plans", None), file("a.txt", Some(0), 2)]);
        assert!(plans.is_same_copy(&changed));
        for other in [
            vec![folder("Plans", None)],
            vec![folder("Plans", None), file("b.txt", Some(0), 1)],
            vec![folder("Plans", None), file("a.txt", None, 1)],
            vec![folder("Plans", None), folder("a.txt", Some(0))],
        ] {
            assert!(!plans.is_same_copy(&list(other)));
        }
    }

    #[test]
    fn a_copy_has_a_limit() {
        let many = |count: usize| vec![file("a", None, 0); count];
        assert!(CopiedList::new(many(MAX_COPIED_ENTRIES)).is_ok());
        let too_many = CopiedList::new(many(MAX_COPIED_ENTRIES + 1));
        assert_eq!(too_many, Err(BadList::TooMany));
    }

    #[test]
    fn the_title_counts_what_was_copied_and_not_what_is_in_it() {
        let list = CopiedList::new(vec![
            folder("Plans", None),
            file("ground.pdf", Some(0), 1),
            file("contract.pdf", None, 1),
            file("notes.txt", None, 1),
        ]);
        let list = list.unwrap();
        assert_eq!(list.title(), ("Plans".to_owned(), 2));
        assert_eq!(list.path_of(1), ["Plans", "ground.pdf"]);
        assert_eq!(list.path_of(9), Vec::<&str>::new());
    }

    #[test]
    fn windows_gets_names_that_it_can_have() {
        let there = [
            "a:b.txt",
            "C:\\x",
            "what?.txt",
            "end. ",
            "CON",
            "nul.txt",
            ".profile",
            "...",
        ];
        let here = pasted(&there, NameRules::Windows);
        let expected = [
            "a_b.txt",
            "C__x",
            "what_.txt",
            "end",
            "_CON",
            "_nul.txt",
            ".profile",
            "_",
        ];
        assert_eq!(here, expected);
    }

    #[test]
    fn linux_keeps_what_it_can() {
        let there = ["a:b.txt", "C:\\x", "CON", ".profile", "what?.txt"];
        assert_eq!(pasted(&there, NameRules::Unix), there);
    }

    #[test]
    fn a_name_cannot_hide_its_end() {
        let here = pasted(&["invoice\u{202e}fdp.exe", "\u{200b}"], NameRules::Unix);
        assert_eq!(here, ["invoicefdp.exe", "_"]);
    }

    #[test]
    fn no_name_comes_twice_in_a_folder() {
        let there = ["a:b.txt", "a?b.txt", "A_B.txt", "a_b (2).txt"];
        let here = pasted(&there, NameRules::Windows);
        assert_eq!(
            here,
            ["a_b.txt", "a_b (2).txt", "A_B (3).txt", "a_b (2) (2).txt"]
        );
        assert_eq!(pasted(&["A", "a"], NameRules::Unix), ["A", "a"]);
        let many = vec!["a.txt"; MAX_COPIED_ENTRIES];
        assert_eq!(pasted(&many, NameRules::Unix)[9_999], "a (10000).txt");

        let elsewhere = vec![
            folder("one", None),
            folder("two", None),
            file("a.txt", Some(0), 1),
            file("a.txt", Some(1), 1),
        ];
        let list = CopiedList::new(elsewhere).unwrap();
        let list = list.with_names_for(NameRules::Windows);
        assert_eq!(names(&list), ["one", "two", "a.txt", "a.txt"]);
    }

    #[test]
    fn a_long_name_keeps_its_extension() {
        let long = format!("{}.pdf", "é".repeat(200));
        let here = pasted(&[&long, &long], NameRules::Unix);
        for name in &here {
            assert!(name.len() <= MAX_LOCAL_NAME && name.ends_with(".pdf"));
        }
        assert!(here[1].ends_with(" (2).pdf"));
        // 204 characters are not too many for Windows.
        assert_eq!(pasted(&[&long], NameRules::Windows), [long]);
        let cut_at_a_space = format!("{} {}", "a".repeat(253), "b".repeat(99));
        let here = pasted(&[&cut_at_a_space], NameRules::Windows);
        assert_eq!(here, ["a".repeat(253)]);
    }

    #[test]
    fn counts_what_arrived_once() {
        let entries = vec![
            folder("Plans", None),
            file("a", Some(0), 10),
            file("empty", None, 0),
            file("b", None, 5),
        ];
        let list = CopiedList::new(entries).unwrap();
        let mut progress = PasteProgress::new(&list);
        assert_eq!(
            (progress.bytes_total(), progress.is_complete()),
            (15, false)
        );

        let read = |progress: &mut PasteProgress, place, start, length| {
            progress.read(place, length);
            progress.arrived(place, start, length);
        };
        // The end was looked at first: that counts for the log, not for the bar.
        read(&mut progress, 1, 8, 2);
        assert_eq!(progress.bytes_done(), 0);
        assert_eq!((progress.files_read(&list), progress.bytes_read()), (1, 2));
        read(&mut progress, 1, 0, 6);
        assert!(!progress.has_all_of(1));
        read(&mut progress, 1, 4, 6);
        assert!(progress.has_all_of(1));
        assert_eq!(progress.bytes_done(), 10);

        read(&mut progress, 1, 0, 10);
        read(&mut progress, 3, 0, u64::MAX);
        read(&mut progress, 99, 0, 1);
        assert!(progress.is_complete());
        assert_eq!((progress.files_read(&list), progress.bytes_read()), (3, 15));
    }

    #[test]
    fn windows_has_no_room_for_long_paths() {
        // The snowman is one unit of UTF-16, the bear two.
        let long = format!("{}🐻", "☃".repeat(250));
        let list = |name: &str| {
            let inside = vec![folder(&long, None), file(name, Some(0), 1)];
            CopiedList::new(inside).unwrap()
        };
        assert!(list("123456").paths_fit(NameRules::Windows));
        assert!(!list("1234567").paths_fit(NameRules::Windows));
        assert!(list("1234567").paths_fit(NameRules::Unix));
    }

    proptest! {
        #[test]
        fn local_names_are_always_names(raw in "\\PC{1,300}", windows: bool) {
            let rules = if windows { NameRules::Windows } else { NameRules::Unix };
            if let Ok(list) = CopiedList::new(vec![file(&raw, None, 1), file(&raw, None, 1)]) {
                let list = list.with_names_for(rules);
                for name in names(&list) {
                    prop_assert!(is_name(name));
                    prop_assert!(length(name, rules) <= MAX_LOCAL_NAME);
                    if windows {
                        prop_assert!(!name.contains(FORBIDDEN_CHARS));
                        prop_assert!(!name.ends_with(['.', ' ']));
                    }
                }
                prop_assert_ne!(names(&list)[0], names(&list)[1]);
            }
        }
    }
}
