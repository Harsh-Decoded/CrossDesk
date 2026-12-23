//! Another program on this computer that has copied something.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, PropMode, Property,
    SelectionRequestEvent,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::selection::{Format, answer, atom, create_window, notify, offer};
use crate::linux::x11::{Display, connect};

/// There is only one clipboard: a test that uses it holds this.
pub(super) fn only_clipboard() -> MutexGuard<'static, ()> {
    static ONLY_CLIPBOARD: Mutex<()> = Mutex::new(());
    // Also after a test that failed with it in its hands.
    let alone = ONLY_CLIPBOARD.lock();
    alone.unwrap_or_else(PoisonError::into_inner)
}

/// Has the clipboard until something else is copied. Formats by their names, with their contents.
pub(super) fn copy(formats: &[(&'static str, &str)]) {
    copy_and(formats, |_| true);
}

/// `answers` hears the name of each format that somebody wants, and says whether there is an answer.
/// It can do something else first.
pub(super) fn copy_and(
    formats: &[(&'static str, &str)],
    answers: impl FnMut(&str) -> bool + Send + 'static,
) {
    offer_on(take_clipboard(), formats, answers);
}

/// A clipboard manager takes over what another program had copied.
pub(super) fn keep(formats: &[(&'static str, &str)]) {
    let connection = take(&["CLIPBOARD_MANAGER", "CLIPBOARD"]);
    offer_on(connection, formats, |_| true);
}

fn offer_on(
    connection: RustConnection,
    formats: &[(&'static str, &str)],
    mut answers: impl FnMut(&str) -> bool + Send + 'static,
) {
    let formats = formats.iter().map(|(name, content)| Format {
        name,
        content: content.as_bytes().to_vec(),
    });
    let offer = offer(&connection, formats.collect()).unwrap();
    serve(connection, move |connection, request| {
        let name = connection.get_atom_name(request.target).unwrap();
        if answers(str::from_utf8(&name.reply().unwrap().name).unwrap()) {
            // Whoever asked can be gone.
            let _ = answer(connection, request, &offer);
        }
    });
}

/// Hands its content over in pieces, as programs do when it is big.
pub(super) fn copy_in_pieces(pieces: &'static [&'static [u8]]) {
    serve(take_clipboard(), |connection, request| {
        let (window, property) = (request.requestor, request.property);
        let incr = atom(connection, "INCR").unwrap();
        let tell_when_taken =
            ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        connection
            .change_window_attributes(window, &tell_when_taken)
            .unwrap();
        connection
            .change_property32(PropMode::REPLACE, window, property, incr, &[1])
            .unwrap();
        notify(connection, request, property).unwrap();
        let end: &[u8] = b"";
        for piece in pieces.iter().chain([&end]) {
            wait_until_taken(connection);
            connection
                .change_property8(PropMode::REPLACE, window, property, request.target, piece)
                .unwrap();
            connection.flush().unwrap();
        }
    });
}

fn wait_until_taken(connection: &RustConnection) {
    loop {
        let event = connection.wait_for_event().unwrap();
        if matches!(event, Event::PropertyNotify(change) if change.state == Property::DELETE) {
            return;
        }
    }
}

fn serve(
    connection: RustConnection,
    mut serve: impl FnMut(&RustConnection, &SelectionRequestEvent) + Send + 'static,
) {
    thread::spawn(move || {
        while let Ok(event) = connection.wait_for_event() {
            match event {
                Event::SelectionRequest(request) => serve(&connection, &request),
                // Something else was copied.
                Event::SelectionClear(_) => return,
                _ => {}
            }
        }
    });
}

/// The clipboard belongs to it as long as there is this connection. It says nothing.
pub(super) fn take_clipboard() -> RustConnection {
    take(&["CLIPBOARD"])
}

fn take(selections: &[&str]) -> RustConnection {
    let Display { connection, root } = connect().unwrap();
    let window = create_window(&connection, root).unwrap();
    for name in selections {
        let selection = atom(&connection, name).unwrap();
        let taking = connection.set_selection_owner(window, selection, x11rb::CURRENT_TIME);
        taking.unwrap().check().unwrap();
    }
    connection
}
