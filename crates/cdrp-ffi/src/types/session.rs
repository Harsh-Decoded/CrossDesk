//! This phone at another device: the messages around a session, and the session itself.

use cdrp_app::SessionNews;
use cdrp_presentation::{KeyAction, Note, NoteKind, RemoteScreen, Rights, ScreenChoice};

/// What happens in a session, for the page that shows it.
#[uniffi::remote(Enum)]
pub enum SessionNews {
    /// Someone at the other device is being asked.
    Waiting(Note),
    /// The person there changed what may be done.
    Rights(Rights),
    /// Text came from the clipboard of the other device.
    ClipboardReceived,
    /// Why nothing of the other device is heard, although it is on. Nothing if it can be heard.
    NoSound(Option<String>),
    Ended(Note),
}

/// The message in the middle of the screen before and after a session: what happens, and one next
/// step.
#[uniffi::remote(Record)]
pub struct Note {
    pub kind: NoteKind,
    pub title: String,
    pub text: String,
    /// Something is going on: show a moving bar.
    pub busy: bool,
    /// "418 902": both people must see the same code.
    pub code: Option<String>,
    /// What the code is for.
    pub code_hint: String,
    /// Ask for the password, with these words above the field.
    pub password: Option<String>,
    /// The strong button. Without one, the button beside the password is the strong one.
    pub again: Option<String>,
    /// The quiet button.
    pub close: String,
    /// Offer to forget the device.
    pub can_forget: bool,
    /// The right device answered, so its picture has the brand colour. Otherwise it is grey.
    pub is_there: bool,
}

#[uniffi::remote(Enum)]
pub enum NoteKind {
    Connecting,
    /// This device cannot turn the video of the other one into a picture.
    NoDecoder,
    /// Someone at the other device is being asked.
    Waiting,
    NoAnswer,
    Declined,
    /// Nobody is asked there, and no password was typed yet.
    NeedsPassword,
    WrongPassword,
    /// A password was typed, but none is set there.
    NoPassword,
    /// No password is set there, and nobody is asked.
    NoWayIn,
    TooManyTries,
    /// It cannot ask about this device now, or takes nobody more.
    Busy,
    Unreachable,
    NoScreen,
    Version,
    /// This device is no longer let in without asking.
    Removed,
    /// Another device answers at the address of a saved one.
    Different,
    /// The other device does not know the password that was typed.
    NotProven,
    Failed,
    EndedHere,
    EndedThere,
    Lost,
}

/// The other device during a session: its name, its screens, and what may be done there.
#[uniffi::remote(Record)]
pub struct RemoteScreen {
    pub device_id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    /// It has Back and Home instead of a keyboard.
    pub is_phone: bool,
    pub screens: Vec<ScreenChoice>,
    /// The ID of the screen that a session shows at the start.
    pub first_screen: Option<u32>,
    /// Whether its mouse pointer is shown at the start. `None` if that cannot be chosen there. Who
    /// may not control it always sees the pointer, and gets no choice.
    pub shows_pointer: Option<bool>,
    pub rights: Rights,
    /// For the menu "Keys", or "Phone".
    pub keys: Vec<KeyAction>,
    /// Back, Home and Recent of a phone. Empty for a computer.
    pub buttons: Vec<KeyAction>,
}

/// One screen of the other device.
#[uniffi::remote(Record)]
pub struct ScreenChoice {
    pub id: u32,
    /// "Screen 1, 1920 × 1080"
    pub label: String,
}
