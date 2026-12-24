//! How Linux and its relatives tell files apart and open them.

use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// What tells a file from others, and from itself after somebody wrote into it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Identity {
    device: u64,
    inode: u64,
    size: u64,
    modified: Moment,
    /// When anything about the file changed last. The system sets it, programs cannot.
    changed: Moment,
}

/// Seconds since 1970, and nanoseconds.
type Moment = (i64, i64);

impl Identity {
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            size: metadata.size(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        }
    }

    pub(super) const fn size(&self) -> u64 {
        self.size
    }

    pub(super) fn is_still(&self, now: &Self) -> bool {
        // On memory sticks and some network drives a file gets another number when the system had
        // to forget it for a while. A file that took the place of this one changed later.
        let same_file = self.inode == now.inode || self.changed == now.changed;
        same_file
            && self.device == now.device
            && self.size == now.size
            && self.modified == now.modified
    }
}

pub(super) fn is_link(metadata: &Metadata) -> bool {
    metadata.is_symlink()
}

/// Fails for a link. A pipe in place of the file must not keep us waiting for its other end, so it
/// is opened without waiting.
pub(super) fn open_without_following(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: Identity = Identity {
        device: 1,
        inode: 2,
        size: 3,
        modified: (4, 5),
        changed: (6, 7),
    };

    #[test]
    fn a_new_number_alone_does_not_make_it_another_file() {
        let forgotten_for_a_while = Identity { inode: 9, ..LISTED };
        assert!(LISTED.is_still(&forgotten_for_a_while));
        let another = Identity {
            changed: (6, 8),
            ..forgotten_for_a_while
        };
        assert!(!LISTED.is_still(&another));
    }

    #[test]
    fn other_rights_do_not_make_it_another_file() {
        let changed = (6, 8);
        assert!(LISTED.is_still(&Identity { changed, ..LISTED }));
    }

    #[test]
    fn everything_else_makes_it_another_file() {
        let modified = (4, 6);
        for now in [
            Identity {
                device: 9,
                ..LISTED
            },
            Identity { size: 9, ..LISTED },
            Identity { modified, ..LISTED },
        ] {
            assert!(!LISTED.is_still(&now), "{now:?}");
        }
    }
}
