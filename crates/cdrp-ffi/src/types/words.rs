//! Words and fixed lists that several screens share.

use cdrp_presentation::{Access, AccessChoice, Choice, KeyAction, Quality, Theme, Words};

/// Every fixed list and sentence that the screens of one app share.
#[uniffi::remote(Record)]
pub struct Words {
    /// The name of the app in every sentence.
    pub company: String,
    /// "computer" or "phone"
    pub here: String,
    pub access: Vec<AccessChoice>,
    pub qualities: Vec<Choice>,
    pub themes: Vec<Choice>,
    pub log_filters: Vec<Choice>,
    /// "Hear what this phone plays"
    pub may_hear: String,
    /// "Use the mouse and keyboard", or on a phone "Tap and type here".
    pub may_control: String,
    pub may_clipboard: String,
    pub may_files: String,
    /// Below "Share the sound" in the settings.
    pub sound_hint: String,
    pub not_saved: String,
    pub nothing_found: String,
    /// More than one device has the name that was typed.
    pub several_found: String,
    pub no_network: String,
    /// In the empty list of devices, before the first connection.
    pub first_start: String,
    /// What the two ways to touch the screen of a computer do, for the settings of a phone.
    pub mouse_hint: String,
    pub touch_hint: String,
}

/// One choice of a list. `id` is "smooth" for `Quality.Smooth`, "dark" for `Theme.Dark` and so on.
#[uniffi::remote(Record)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

/// "Who can connect"
#[uniffi::remote(Enum)]
pub enum Access {
    /// Anyone the person at this device allows.
    Ask,
    /// The same, or with the password.
    AskOrPassword,
    OnlyPassword,
    Nobody,
}

#[uniffi::remote(Record)]
pub struct AccessChoice {
    pub access: Access,
    pub label: String,
    /// For a narrow row on a phone.
    pub short_label: String,
    /// What it means, in one line.
    pub meaning: String,
    /// What it is good for, below the choice.
    pub detail: String,
}

/// How the picture of the other device is sent.
#[uniffi::remote(Enum)]
pub enum Quality {
    Smooth,
    Balanced,
    Sharp,
}

#[uniffi::remote(Enum)]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// A key combination a person can send, or an action on a phone. `id` stays the same when the
/// words change.
#[uniffi::remote(Record)]
pub struct KeyAction {
    pub id: String,
    pub label: String,
    /// "Ctrl Alt Del", or empty on a phone.
    pub keys: String,
    /// The keys as evdev codes: pressed in this order, released the other way round.
    pub codes: Vec<u16>,
}
