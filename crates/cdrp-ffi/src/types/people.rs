//! People who connect to this device: who asks, who is there, and what they may do.

use cdrp_app::Answer;
use cdrp_presentation::{AndroidHints, Ask, Notice, People, Person, Right, Rights};

/// What a connected person may do. Seeing the screen is always part of it.
#[uniffi::remote(Record)]
pub struct Rights {
    /// Hear what the device plays. Never its microphone.
    pub hear: bool,
    pub control: bool,
    pub clipboard: bool,
    pub files: bool,
}

/// One of the `Rights`.
#[uniffi::remote(Enum)]
pub enum Right {
    Hear,
    Control,
    Clipboard,
    Files,
}

/// Someone wants to connect to this device.
#[uniffi::remote(Record)]
pub struct Ask {
    pub id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    /// "Karim's PC wants to connect"
    pub title: String,
    /// "Windows, XV4B-7MEJ-QR3S, 203.0.113.131"
    pub about: String,
    /// "418 902"
    pub code: String,
    pub code_hint: String,
    /// What they ask for.
    pub rights: Rights,
    /// There is a tick for hearing this device. Not for an older version of the app, and not while
    /// the sound is not shared at all.
    pub can_hear: bool,
}

/// The answer of the person at this device to an `Ask`.
#[uniffi::remote(Record)]
pub struct Answer {
    pub allow: bool,
    pub rights: Rights,
    /// Let this device in without asking from now on.
    pub always: bool,
}

/// Everybody who is connected.
#[uniffi::remote(Record)]
pub struct People {
    /// Whoever came first is first.
    pub persons: Vec<Person>,
    /// "3 connected"
    pub title: String,
    /// "1 controls, 2 watch"
    pub summary: String,
}

/// One connected person, in the list and on their own page.
#[uniffi::remote(Record)]
pub struct Person {
    pub session_id: String,
    pub device_id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    pub address: String,
    /// What it was allowed to do.
    pub rights: Rights,
    /// It can be allowed to hear this device. An older version of the app cannot.
    pub can_hear: bool,
    /// It really can tap and type here now: it has the right, and Android lets it.
    pub controls: bool,
    /// "Controls, since 09:14"
    pub summary: String,
    /// "Linux, connected since 09:14"
    pub about: String,
    /// "Without asking" or "You allowed it at 10:02"
    pub how: String,
    /// The name of the "End" button for a screen reader.
    pub end_label: String,
}

/// What the system shows for the app.
#[uniffi::remote(Record)]
pub struct Notice {
    pub title: String,
    pub text: String,
    /// The button, if there is one.
    pub action: Option<String>,
}

/// What an Android phone says beside "Who can connect", because Android has the last word there.
#[uniffi::remote(Record)]
pub struct AndroidHints {
    /// Android asked whether the screen may be shared, and the answer was no.
    pub refused: Notice,
    /// As long as others cannot tap and type on this phone.
    pub only_watching: Notice,
    /// As long as Android does not show the notices of the app.
    pub notices_off: Notice,
    /// Android was asked whether the app may record audio, and the answer was no.
    pub sound_refused: Notice,
    /// In the question of someone who wants to connect, when another app lies over it.
    pub covered: Notice,
    /// Below the password.
    pub after_restart: String,
}
