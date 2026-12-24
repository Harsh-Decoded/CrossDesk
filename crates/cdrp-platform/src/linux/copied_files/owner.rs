//! Notices when somebody copies something, in whatever program.

use std::mem;

use cdrp_application::ports::SystemError;
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask, SelectionNotifyEvent};
use x11rb::protocol::xproto::{Atom, ConnectionExt as _, Timestamp, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::selection::atom;
use crate::linux::x11::{Display, connect, system_error};

/// The version of the XFIXES extension in which all of this exists.
const XFIXES_VERSION: (u32, u32) = (2, 0);

/// How soon a clipboard manager fills a clipboard that became empty. In milliseconds, as the X
/// server tells the time.
const REFILL_TIME: Timestamp = 2000;

/// What happened to the clipboard. If it was more than one thing, the last of these counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Change {
    Nothing,
    /// Nobody copied anything. A program has ended, and what it had copied is gone, or a clipboard
    /// manager such as the one of KDE keeps it from now on.
    Handover,
    Copy,
}

pub(super) struct ClipboardOwner {
    /// Hears from the X server when the clipboard gets another owner, or the same one again.
    connection: RustConnection,
    /// Belongs to the clipboard manager, if there is one.
    manager: Atom,
    /// Who took the clipboard last, and when. The desktop of GNOME tells every copy twice, and only
    /// this shows that it is the same one.
    latest: (Window, Timestamp),
    /// Since when the clipboard is empty.
    empty_since: Option<Timestamp>,
}

impl ClipboardOwner {
    pub fn watch() -> Result<Self, SystemError> {
        let Display { connection, root } = connect().map_err(SystemError::Unsupported)?;
        ask_for_events(&connection, root).map_err(system_error)?;
        Ok(Self {
            manager: atom(&connection, "CLIPBOARD_MANAGER").map_err(system_error)?,
            connection,
            latest: (x11rb::NONE, x11rb::CURRENT_TIME),
            empty_since: None,
        })
    }

    /// What happened since the last time somebody asked this.
    pub fn change(&mut self) -> Result<Change, SystemError> {
        // The answer comes after all events, so none is overlooked.
        self.connection.sync().map_err(system_error)?;
        let mut change = Change::Nothing;
        while let Some(event) = self.connection.poll_for_event().map_err(system_error)? {
            if let Event::XfixesSelectionNotify(event) = event {
                change = change.max(self.look_at(&event).map_err(system_error)?);
            }
        }
        Ok(change)
    }

    fn look_at(&mut self, event: &SelectionNotifyEvent) -> Result<Change, ReplyError> {
        let latest = (event.owner, event.selection_timestamp);
        let before = mem::replace(&mut self.latest, latest);
        if latest == before {
            return Ok(Change::Nothing);
        }
        let empty_since = self.empty_since.take();
        if event.owner == x11rb::NONE {
            self.empty_since = Some(event.timestamp);
            return Ok(Change::Handover);
        }
        let refills = empty_since.is_some_and(|since| {
            // This clock starts again at 0 after seven weeks.
            event.timestamp.wrapping_sub(since) <= REFILL_TIME
        });
        let (owner_before, _) = before;
        if refills || self.takes_over(event.owner, owner_before)? {
            Ok(Change::Handover)
        } else {
            Ok(Change::Copy)
        }
    }

    /// Whether the clipboard went from another program to the clipboard manager.
    fn takes_over(&self, owner: Window, before: Window) -> Result<bool, ReplyError> {
        let manager = self.connection.get_selection_owner(self.manager)?;
        let manager = manager.reply()?.owner;
        // All windows of a program have the same number, except for the bits of this mask.
        let program = |window: Window| window & !self.connection.setup().resource_id_mask;
        let is_manager = manager != x11rb::NONE && program(owner) == program(manager);
        Ok(is_manager && program(owner) != program(before))
    }

    #[cfg(test)]
    pub fn lose_connection(&self) {
        use std::os::fd::AsFd;
        let socket = self.connection.stream().as_fd().try_clone_to_owned();
        let socket = std::os::unix::net::UnixStream::from(socket.unwrap());
        socket.shutdown(std::net::Shutdown::Both).unwrap();
    }
}

fn ask_for_events(connection: &RustConnection, root: Window) -> Result<(), ReplyError> {
    let (major, minor) = XFIXES_VERSION;
    connection.xfixes_query_version(major, minor)?.reply()?;
    let clipboard = atom(connection, "CLIPBOARD")?;
    let changes = SelectionEventMask::SET_SELECTION_OWNER
        | SelectionEventMask::SELECTION_WINDOW_DESTROY
        | SelectionEventMask::SELECTION_CLIENT_CLOSE;
    connection
        .xfixes_select_selection_input(root, clipboard, changes)?
        .check()
}
