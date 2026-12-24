//! Reads the clipboard of X11 in any format.
//!
//! `arboard` cannot read the format of Ubuntu's desktop icons, and "there are no files" and "the
//! program does not answer" look the same there.

use std::thread;
use std::time::{Duration, Instant};

use cdrp_application::ports::SystemError;
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, GetPropertyReply, Property, Window,
};
use x11rb::rust_connection::RustConnection;

use super::selection::{atom, create_window};
use crate::linux::x11::{Display, connect, system_error};

const LOOK_AGAIN: Duration = Duration::from_millis(1);

/// Asks the program that has the clipboard. An error if it does not answer.
pub(super) struct ClipboardReader {
    connection: RustConnection,
    window: Window,
    clipboard: Atom,
    /// The place on the window where the other program leaves its answer.
    property: Atom,
    incr: Atom,
    /// How long the other program may take for each answer.
    limit: Duration,
}

impl ClipboardReader {
    pub fn new(limit: Duration) -> Result<Self, SystemError> {
        let Display { connection, root } = connect().map_err(SystemError::Unsupported)?;
        let window = create_window(&connection, root).map_err(system_error)?;
        let find = |name| atom(&connection, name).map_err(system_error);
        Ok(Self {
            window,
            clipboard: find("CLIPBOARD")?,
            property: find("CROSSDESK_ANSWER")?,
            incr: find("INCR")?,
            limit,
            connection,
        })
    }

    pub fn atom(&self, format: &str) -> Result<Atom, SystemError> {
        atom(&self.connection, format).map_err(system_error)
    }

    /// All formats that the clipboard has.
    pub fn formats(&self) -> Result<Vec<Atom>, SystemError> {
        let list = self.read("TARGETS")?.unwrap_or_default();
        let (atoms, _) = list.as_chunks();
        Ok(atoms.iter().copied().map(Atom::from_ne_bytes).collect())
    }

    /// `None` if the clipboard does not have this format.
    pub fn read(&self, format: &str) -> Result<Option<Vec<u8>>, SystemError> {
        let format = self.atom(format)?;
        self.ask_for(format).map_err(system_error)?;
        let property = self.wait_for(|event| match event {
            Event::SelectionNotify(answer) if answer.target == format => Some(answer.property),
            _ => None,
        })?;
        if property == x11rb::NONE {
            return Ok(None);
        }
        let answer = self.take_answer().map_err(system_error)?;
        if answer.type_ == self.incr {
            return self.read_in_pieces().map(Some);
        }
        Ok(Some(answer.value))
    }

    fn ask_for(&self, format: Atom) -> Result<(), ReplyError> {
        let now = x11rb::CURRENT_TIME;
        self.connection
            .convert_selection(self.window, self.clipboard, format, self.property, now)?
            .check()
    }

    /// Big contents come like this. An empty piece is the end.
    fn read_in_pieces(&self) -> Result<Vec<u8>, SystemError> {
        let mut content = Vec::new();
        loop {
            self.wait_for(|event| match event {
                Event::PropertyNotify(change) if change.state == Property::NEW_VALUE => Some(()),
                _ => None,
            })?;
            let piece = self.take_answer().map_err(system_error)?.value;
            if piece.is_empty() {
                return Ok(content);
            }
            content.extend(piece);
        }
    }

    /// Takes it away from the window, which is the sign for the next piece.
    fn take_answer(&self) -> Result<GetPropertyReply, ReplyError> {
        let (any_type, no_limit) = (AtomEnum::ANY, u32::MAX / 4);
        self.connection
            .get_property(true, self.window, self.property, any_type, 0, no_limit)?
            .reply()
    }

    /// Skips all events until `find` finds something.
    fn wait_for<T>(&self, find: impl Fn(Event) -> Option<T>) -> Result<T, SystemError> {
        let end = Instant::now() + self.limit;
        loop {
            match self.connection.poll_for_event().map_err(system_error)? {
                Some(event) => {
                    if let Some(found) = find(event) {
                        return Ok(found);
                    }
                }
                None if Instant::now() < end => thread::sleep(LOOK_AGAIN),
                None => {
                    let message = "the program that has the clipboard does not answer";
                    return Err(SystemError::Other(message.to_owned()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::other_program::{copy, copy_in_pieces, only_clipboard};
    use super::*;

    const PATIENCE: Duration = Duration::from_secs(20);

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn a_format_that_is_not_there_is_no_error() {
        let _alone = only_clipboard();
        let clipboard = ClipboardReader::new(PATIENCE).unwrap();
        copy(&[("text/html", "<b>a</b> note"), ("UTF8_STRING", "a note")]);
        let note = clipboard.read("UTF8_STRING").unwrap();
        assert_eq!(note.unwrap(), b"a note");
        assert_eq!(clipboard.read("text/uri-list").unwrap(), None);

        let formats = clipboard.formats().unwrap();
        let has = |format| formats.contains(&clipboard.atom(format).unwrap());
        assert!(has("text/html") && has("UTF8_STRING") && !has("text/uri-list"));
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn a_content_that_comes_in_pieces_is_put_together() {
        let _alone = only_clipboard();
        let clipboard = ClipboardReader::new(PATIENCE).unwrap();
        copy_in_pieces(&[b"copy\nfile:///a", b"/one.txt", b"\nfile:///a/two"]);
        for _ in 0..2 {
            let content = clipboard.read("x-special/gnome-copied-files").unwrap();
            let content = String::from_utf8(content.unwrap()).unwrap();
            assert_eq!(content, "copy\nfile:///a/one.txt\nfile:///a/two");
        }
    }
}
