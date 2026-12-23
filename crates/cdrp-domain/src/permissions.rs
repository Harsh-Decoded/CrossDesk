//! What a remote viewer is allowed to do during a session.

use serde::{Deserialize, Serialize};

/// One capability a host can grant to a viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    ViewScreen,
    ControlInput,
    Clipboard,
    FileTransfer,
    /// Hears what the host plays. Never its microphone.
    Sound,
}

impl Permission {
    pub const ALL: [Permission; 5] = [
        Permission::ViewScreen,
        Permission::ControlInput,
        Permission::Clipboard,
        Permission::FileTransfer,
        Permission::Sound,
    ];

    const fn bit(self) -> u32 {
        match self {
            Permission::ViewScreen => 1,
            Permission::ControlInput => 1 << 1,
            Permission::Clipboard => 1 << 2,
            Permission::FileTransfer => 1 << 3,
            Permission::Sound => 1 << 4,
        }
    }
}

/// A set of [`Permission`]s. Stored as bits so it is cheap to copy and send on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct PermissionSet(u32);

impl PermissionSet {
    const VALID_BITS: u32 = 0b1_1111;

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn all() -> Self {
        Self(Self::VALID_BITS)
    }

    pub const fn view_only() -> Self {
        Self(Permission::ViewScreen.bit())
    }

    /// What is ticked before someone chooses: everything but files.
    pub const fn usual() -> Self {
        Self::all().without(Permission::FileTransfer)
    }

    /// What it takes to copy files on one device and paste them on the other. Whoever has these
    /// rights can also open CrossDesk on this device and press "Send a file".
    pub const fn copied_files() -> Self {
        Self::empty()
            .with(Permission::ControlInput)
            .with(Permission::Clipboard)
            .with(Permission::FileTransfer)
    }

    /// Builds a set from wire bits. Unknown bits are dropped so a peer cannot smuggle flags.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::VALID_BITS)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn allows(self, permission: Permission) -> bool {
        self.0 & permission.bit() != 0
    }

    pub const fn allows_all(self, permissions: Self) -> bool {
        self.0 & permissions.0 == permissions.0
    }

    #[must_use]
    pub const fn with(self, permission: Permission) -> Self {
        Self(self.0 | permission.bit())
    }

    #[must_use]
    pub const fn without(self, permission: Permission) -> Self {
        Self(self.0 & !permission.bit())
    }

    /// Keeps only permissions present in both sets. Used to cap a request by host policy.
    #[must_use]
    pub const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Permission> {
        Permission::ALL.into_iter().filter(move |p| self.allows(*p))
    }
}

impl FromIterator<Permission> for PermissionSet {
    fn from_iter<T: IntoIterator<Item = Permission>>(iter: T) -> Self {
        iter.into_iter().fold(Self::empty(), Self::with)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_set_allows_nothing() {
        let set = PermissionSet::empty();
        assert!(Permission::ALL.iter().all(|p| !set.allows(*p)));
    }

    #[test]
    fn all_set_allows_everything() {
        let set = PermissionSet::all();
        assert!(Permission::ALL.iter().all(|p| set.allows(*p)));
    }

    #[test]
    fn with_and_without_toggle_one_permission() {
        let set = PermissionSet::empty().with(Permission::Clipboard);
        assert!(set.allows(Permission::Clipboard));
        assert!(!set.allows(Permission::ControlInput));
        assert!(
            !set.without(Permission::Clipboard)
                .allows(Permission::Clipboard)
        );
    }

    #[test]
    fn unknown_wire_bits_are_dropped() {
        let set = PermissionSet::from_bits_truncate(u32::MAX);
        assert_eq!(set, PermissionSet::all());
    }

    #[test]
    fn the_bits_of_earlier_versions_do_not_change() {
        let before_sound = PermissionSet::from_bits_truncate(0b1111);
        assert_eq!(
            before_sound,
            PermissionSet::all().without(Permission::Sound)
        );
        assert_eq!(PermissionSet::all().bits(), 0b1_1111);
    }

    #[test]
    fn hearing_is_usual_and_files_are_not() {
        assert!(PermissionSet::usual().allows(Permission::Sound));
        assert!(!PermissionSet::usual().allows(Permission::FileTransfer));
        assert!(!PermissionSet::view_only().allows(Permission::Sound));
    }

    #[test]
    fn intersect_caps_requested_permissions() {
        let requested = PermissionSet::all();
        let policy = PermissionSet::view_only().with(Permission::Clipboard);
        let granted = requested.intersect(policy);
        assert!(granted.allows(Permission::ViewScreen));
        assert!(granted.allows(Permission::Clipboard));
        assert!(!granted.allows(Permission::ControlInput));
        assert!(!granted.allows(Permission::FileTransfer));
    }

    #[test]
    fn copied_files_need_mouse_clipboard_and_files() {
        let needed = PermissionSet::copied_files();
        assert!(PermissionSet::all().allows_all(needed));
        assert!(!PermissionSet::usual().allows_all(needed));
        for missing in [
            Permission::ControlInput,
            Permission::Clipboard,
            Permission::FileTransfer,
        ] {
            assert!(!PermissionSet::all().without(missing).allows_all(needed));
        }
    }

    #[test]
    fn collects_from_iterator() {
        let set: PermissionSet = [Permission::ViewScreen, Permission::FileTransfer]
            .into_iter()
            .collect();
        assert_eq!(set.iter().count(), 2);
    }
}
