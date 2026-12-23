//! Puts contents on the clipboard of X11, in several formats at once.
//!
//! `arboard` can offer files too, but not in the format that the desktop icons of Ubuntu need.

use std::sync::Arc;
use std::thread;

use cdrp_application::ports::SystemError;
use x11rb::connection::{Connection, RequestConnection as _};
use x11rb::cookie::{Cookie, VoidCookie};
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::linux::x11::{Display, connect, system_error};

/// What a request needs besides the content itself, generously.
const REQUEST_HEADER: usize = 64;

/// One format of the content, by its name on the clipboard.
pub(super) struct Format {
    pub name: &'static str,
    pub content: Vec<u8>,
}

/// The clipboard belongs to this until it is given up or another program takes it.
pub(super) struct Selection {
    connection: Arc<RustConnection>,
    clipboard: Atom,
    window: Window,
}

pub(super) struct Offer {
    formats: Vec<(Atom, Vec<u8>)>,
    /// Asks which formats there are.
    targets: Atom,
}

impl Selection {
    pub fn take(formats: Vec<Format>) -> Result<Self, SystemError> {
        let Display { connection, root } = connect().map_err(SystemError::Unsupported)?;
        // The names of 10,000 files need less than half of what an X server takes in one request.
        // So the protocol for bigger contents (INCR) is not needed.
        let limit = connection.maximum_request_bytes();
        let fits = |format: &Format| format.content.len() + REQUEST_HEADER <= limit;
        if !formats.iter().all(fits) {
            return Err(SystemError::Other("too much for the clipboard".to_owned()));
        }

        let clipboard = atom(&connection, "CLIPBOARD").map_err(system_error)?;
        let offer = offer(&connection, formats).map_err(system_error)?;
        let window = create_window(&connection, root).map_err(system_error)?;
        connection
            .set_selection_owner(window, clipboard, x11rb::CURRENT_TIME)
            .map_err(system_error)?;
        let connection = Arc::new(connection);
        let selection = Self {
            connection: Arc::clone(&connection),
            clipboard,
            window,
        };
        if !selection.is_ours() {
            return Err(SystemError::Other("the clipboard is taken".to_owned()));
        }
        thread::Builder::new()
            .name("crossdesk-clipboard".to_owned())
            .spawn(move || answer_requests(&connection, window, &offer))
            .map_err(system_error)?;
        Ok(selection)
    }

    /// Whether no other program has taken the clipboard. No if the X server is gone.
    pub fn is_ours(&self) -> bool {
        let owner = self.connection.get_selection_owner(self.clipboard);
        let owner = owner.map_err(ReplyError::from).and_then(Cookie::reply);
        owner.is_ok_and(|owner| owner.owner == self.window)
    }

    /// Nothing happens if another program has taken the clipboard.
    pub fn give_up(&self) {
        // The server takes the clipboard away from a window that is gone, and only from that one.
        // It also ends the thread. Waiting for the answer means that nobody finds it any more.
        let destroyed = self.connection.destroy_window(self.window);
        if let Err(error) = destroyed
            .map_err(ReplyError::from)
            .and_then(VoidCookie::check)
        {
            tracing::debug!(%error, "it was given up before, or the X server is gone");
        }
    }
}

impl Drop for Selection {
    fn drop(&mut self) {
        self.give_up();
    }
}

pub(super) fn atom(connection: &RustConnection, name: &str) -> Result<Atom, ReplyError> {
    let cookie = connection.intern_atom(false, name.as_bytes())?;
    Ok(cookie.reply()?.atom)
}

pub(super) fn offer(
    connection: &RustConnection,
    formats: Vec<Format>,
) -> Result<Offer, ReplyError> {
    let with_atom = |format: Format| Ok((atom(connection, format.name)?, format.content));
    Ok(Offer {
        formats: formats
            .into_iter()
            .map(with_atom)
            .collect::<Result<_, ReplyError>>()?,
        targets: atom(connection, "TARGETS")?,
    })
}

/// Never on the screen. The clipboard can only belong to a window.
pub(super) fn create_window(
    connection: &RustConnection,
    root: Window,
) -> Result<Window, x11rb::errors::ReplyOrIdError> {
    let window = connection.generate_id()?;
    // When it is destroyed, and when another program leaves an answer on it.
    let events = EventMask::STRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE;
    let tell_events = CreateWindowAux::new().event_mask(events);
    let input_only = WindowClass::INPUT_ONLY;
    connection
        .create_window(0, window, root, 0, 0, 1, 1, 0, input_only, 0, &tell_events)?
        .check()?;
    Ok(window)
}

fn answer_requests(connection: &RustConnection, window: Window, offer: &Offer) {
    // An error means that the X server is gone.
    while let Ok(event) = connection.wait_for_event() {
        match event {
            Event::DestroyNotify(destroyed) if destroyed.window == window => return,
            Event::SelectionRequest(request) => {
                if let Err(error) = answer(connection, &request, offer) {
                    tracing::debug!(%error, "a program did not get the copied files");
                }
            }
            _ => {}
        }
    }
}

pub(super) fn answer(
    connection: &RustConnection,
    request: &SelectionRequestEvent,
    offer: &Offer,
) -> Result<(), ReplyError> {
    let (requestor, target) = (request.requestor, request.target);
    // Old programs leave the choice of the property to the owner.
    let property = if request.property == x11rb::NONE {
        target
    } else {
        request.property
    };
    let content = offer.formats.iter().find(|(format, _)| *format == target);
    let is_known = if target == offer.targets {
        let formats = offer.formats.iter().map(|(format, _)| *format);
        let targets: Vec<Atom> = formats.chain([offer.targets]).collect();
        let kind = AtomEnum::ATOM;
        connection
            .change_property32(PropMode::REPLACE, requestor, property, kind, &targets)?
            .check()?;
        true
    } else if let Some((format, content)) = content {
        connection
            .change_property8(PropMode::REPLACE, requestor, property, *format, content)?
            .check()?;
        true
    } else {
        false
    };
    let property = if is_known { property } else { x11rb::NONE };
    notify(connection, request, property)
}

/// Tells whoever asked where the content is.
pub(super) fn notify(
    connection: &RustConnection,
    request: &SelectionRequestEvent,
    property: Atom,
) -> Result<(), ReplyError> {
    let notify = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: request.time,
        requestor: request.requestor,
        selection: request.selection,
        target: request.target,
        property,
    };
    connection
        .send_event(false, request.requestor, EventMask::NO_EVENT, notify)?
        .check()
}
