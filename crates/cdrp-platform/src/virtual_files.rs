//! How copied files are described to Windows.
//!
//! Windows calls files that exist only as a list "virtual files". Each has a path that begins in
//! the folder where somebody pastes it, such as `Plans\ground.pdf`.

use cdrp_domain::copied_files::{CopiedList, EntryKind, MAX_WINDOWS_PATH};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VirtualFile {
    /// Where the file or folder is in the list of the other device.
    pub(crate) place: usize,
    pub(crate) path: String,
    pub(crate) kind: EntryKind,
    /// Seconds since 1970.
    pub(crate) modified: Option<u64>,
}

/// Leaves out what Windows cannot take, and everything in such a folder. This is the last guard:
/// nobody who pastes would notice that something is missing, so the core refuses such lists before.
pub(crate) fn virtual_files(list: &CopiedList) -> Vec<VirtualFile> {
    // One for each place in the list. A folder always comes before what is in it.
    let mut paths: Vec<Option<String>> = Vec::with_capacity(list.entries().len());
    for entry in list.entries() {
        let path = match entry.folder {
            None => Some(entry.name.clone()),
            Some(folder) => match paths.get(folder) {
                Some(Some(folder)) => Some(format!("{folder}\\{}", entry.name)),
                _ => None,
            },
        };
        let fits = |path: &String| path.encode_utf16().count() <= MAX_WINDOWS_PATH;
        paths.push(path.filter(fits).filter(|_| is_plain_name(&entry.name)));
    }
    let entries = list.entries().iter().zip(paths).enumerate();
    let files = entries.filter_map(|(place, (entry, path))| {
        Some(VirtualFile {
            place,
            path: path?,
            kind: entry.kind,
            modified: entry.modified,
        })
    });
    files.collect()
}

/// The names come from another device. The core made them fit for Windows, but a mistake there must
/// not let a file land outside of the folder: `..` leads out of it, also as `.. `, because Windows
/// ignores spaces and dots at the end.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.contains(['\\', '/', ':'])
        && !name.contains(char::is_control)
}

#[cfg(test)]
mod tests {
    use cdrp_domain::copied_files::CopiedEntry;

    use super::*;

    fn entry(name: &str, folder: Option<usize>, kind: EntryKind) -> CopiedEntry {
        CopiedEntry {
            name: name.to_owned(),
            folder,
            kind,
            modified: None,
        }
    }

    fn file(name: &str, folder: Option<usize>) -> CopiedEntry {
        entry(name, folder, EntryKind::File { size: 1 })
    }

    fn folder(name: &str, folder: Option<usize>) -> CopiedEntry {
        entry(name, folder, EntryKind::Folder)
    }

    fn paths(entries: Vec<CopiedEntry>) -> Vec<(usize, String)> {
        let files = virtual_files(&CopiedList::new(entries).unwrap());
        let paths = files.into_iter().map(|file| (file.place, file.path));
        paths.collect()
    }

    #[test]
    fn a_path_begins_where_the_files_are_pasted() {
        let here = paths(vec![
            folder("Plans", None),
            folder("old", Some(0)),
            file("Größe ☃.txt", Some(1)),
            file("notes.txt", None),
        ]);
        let expected = [
            "Plans",
            "Plans\\old",
            "Plans\\old\\Größe ☃.txt",
            "notes.txt",
        ];
        let expected = expected.map(str::to_owned);
        assert!(here.into_iter().eq(expected.into_iter().enumerate()));
    }

    #[test]
    fn no_name_leads_out_of_the_folder() {
        for name in [
            "..\\evil", "C:evil", "C:\\evil", ".. ", "...", "a.txt ", "a\nb",
        ] {
            assert_eq!(paths(vec![file(name, None)]), [], "{name:?}");
        }
        assert!(!is_plain_name(".."));
        assert!(!is_plain_name("a/b"));
        assert!(is_plain_name(".profile"));
    }

    #[test]
    fn what_is_in_a_bad_folder_is_left_out_too() {
        let here = paths(vec![
            folder("C:", None),
            folder("inner", Some(0)),
            file("a.txt", Some(1)),
            file("b.txt", None),
        ]);
        assert_eq!(here, [(3, "b.txt".to_owned())]);
    }

    #[test]
    fn a_path_that_is_too_long_is_left_out() {
        // The snowman is one unit, the bear two.
        let long = format!("{}🐻", "☃".repeat(250));
        let here = paths(vec![
            folder(&long, None),
            file("123456", Some(0)),
            file("1234567", Some(0)),
        ]);
        let places: Vec<usize> = here.iter().map(|(place, _)| *place).collect();
        assert_eq!(places, [0, 1]);
        assert_eq!(here[1].1.encode_utf16().count(), MAX_WINDOWS_PATH);
    }
}
