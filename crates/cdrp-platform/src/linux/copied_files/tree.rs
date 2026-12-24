//! The copied files as the kernel asks for them: folders and files with numbers.

use std::collections::BTreeMap;
use std::ffi::OsStr;

use cdrp_domain::copied_files::{CopiedList, EntryKind};

/// The folder with everything in it. FUSE demands this number.
pub(super) const ROOT: u64 = 1;

/// The number of an entry is its place in the list plus this.
const FIRST_ENTRY: usize = 2;

pub(super) struct Node {
    pub kind: EntryKind,
    /// Seconds since 1970.
    pub modified: Option<u64>,
    /// The number of the folder it is in. The outermost one is in itself.
    pub folder: u64,
    /// What is in it, if it is a folder.
    children: BTreeMap<String, u64>,
}

impl Node {
    pub fn child(&self, name: &OsStr) -> Option<u64> {
        self.children.get(name.to_str()?).copied()
    }

    /// Always in the same order.
    pub fn children(&self) -> impl Iterator<Item = (&str, u64)> {
        let children = self.children.iter();
        children.map(|(name, number)| (name.as_str(), *number))
    }
}

/// The node with the number `n` is at `n - 1`.
pub(super) struct Tree(Vec<Node>);

impl Tree {
    pub fn new(list: &CopiedList) -> Self {
        let root = Node {
            kind: EntryKind::Folder,
            modified: None,
            folder: ROOT,
            children: BTreeMap::new(),
        };
        let mut nodes = vec![root];
        for (place, entry) in list.entries().iter().enumerate() {
            let folder = entry.folder.map_or(ROOT, number_of);
            if let Some(folder) = index_of(folder).and_then(|index| nodes.get_mut(index)) {
                let name = entry.name.clone();
                folder.children.insert(name, number_of(place));
            }
            nodes.push(Node {
                kind: entry.kind,
                modified: entry.modified,
                folder,
                children: BTreeMap::new(),
            });
        }
        Self(nodes)
    }

    pub fn node(&self, number: u64) -> Option<&Node> {
        self.0.get(index_of(number)?)
    }
}

fn index_of(number: u64) -> Option<usize> {
    usize::try_from(number).ok()?.checked_sub(1)
}

fn number_of(place: usize) -> u64 {
    (place + FIRST_ENTRY) as u64
}

/// Where the node stands in the list. `None` for the outermost folder.
pub(super) fn place_of(number: u64) -> Option<usize> {
    usize::try_from(number).ok()?.checked_sub(FIRST_ENTRY)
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

    fn tree() -> Tree {
        let list = CopiedList::new(vec![
            entry("Plans", None, EntryKind::Folder),
            entry("ground.pdf", Some(0), EntryKind::File { size: 7 }),
            entry("old", Some(0), EntryKind::Folder),
            entry("ground.pdf", Some(2), EntryKind::File { size: 9 }),
            entry("note.txt", None, EntryKind::File { size: 0 }),
        ]);
        Tree::new(&list.unwrap())
    }

    /// Goes from folder to folder, as the kernel does.
    fn walk(tree: &Tree, path: &[&str]) -> Option<u64> {
        path.iter().try_fold(ROOT, |folder, name| {
            tree.node(folder)?.child(OsStr::new(name))
        })
    }

    #[test]
    fn a_path_leads_to_its_place_in_the_list() {
        let tree = tree();
        let place = |path: &[&str]| walk(&tree, path).and_then(place_of);
        assert_eq!(place(&["Plans"]), Some(0));
        assert_eq!(place(&["Plans", "ground.pdf"]), Some(1));
        assert_eq!(place(&["Plans", "old", "ground.pdf"]), Some(3));
        assert_eq!(place(&["note.txt"]), Some(4));
        assert_eq!(place(&[]), None);
    }

    #[test]
    fn what_is_not_in_the_list_is_not_there() {
        let tree = tree();
        assert_eq!(walk(&tree, &["ground.pdf"]), None);
        assert_eq!(walk(&tree, &["note.txt", "ground.pdf"]), None);
        assert!(tree.node(0).is_none());
        assert!(tree.node(7).is_none());
    }

    #[test]
    fn a_folder_knows_what_is_in_it_and_where_it_is() {
        let tree = tree();
        let names = |number| -> Vec<&str> {
            let children = tree.node(number).unwrap().children();
            children.map(|(name, _)| name).collect()
        };
        assert_eq!(names(ROOT), ["Plans", "note.txt"]);
        let plans = walk(&tree, &["Plans"]).unwrap();
        assert_eq!(names(plans), ["ground.pdf", "old"]);
        let old = walk(&tree, &["Plans", "old"]).unwrap();
        assert_eq!(tree.node(old).unwrap().folder, plans);
        assert_eq!(tree.node(plans).unwrap().folder, ROOT);
        assert_eq!(tree.node(ROOT).unwrap().folder, ROOT);
    }
}
