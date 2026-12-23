//! Words that several screens share, so that one thing is said in one way everywhere.

use cdrp_domain::password_policy::{PasswordPolicyError, validate_access_password};
use cdrp_domain::{Permission, PermissionSet, Platform, SoundProblem, VideoSettings};
use serde::{Deserialize, Serialize};

use crate::brand::Brand;

/// "Windows", "Linux", "Android" or "iPhone".
pub const fn system_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Windows => "Windows",
        Platform::Linux => "Linux",
        Platform::Android => "Android",
        Platform::Ios => "iPhone",
        Platform::Unknown => "Unknown system",
    }
}

/// "computer" or "phone", as in "This computer".
pub(crate) const fn kind_of(platform: Platform) -> &'static str {
    match platform {
        Platform::Android | Platform::Ios => "phone",
        _ => "computer",
    }
}

// ---------------------------------------------------------------- who can connect

/// "Who can connect": one choice, made of three settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    /// Anyone the person at this device allows.
    Ask,
    /// The same, or with the password.
    AskOrPassword,
    OnlyPassword,
    Nobody,
}

/// The three settings behind [`Access`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessSettings {
    /// Others can reach this device at all.
    pub hosting: bool,
    pub may_ask: bool,
    pub password_set: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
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

impl Access {
    pub const ALL: [Self; 4] = [
        Self::Ask,
        Self::AskOrPassword,
        Self::OnlyPassword,
        Self::Nobody,
    ];

    /// Old settings can say that nobody may ask although no password is set. That is shown as
    /// "Only with a password".
    pub const fn from_settings(settings: AccessSettings) -> Self {
        match (settings.hosting, settings.may_ask, settings.password_set) {
            (false, _, _) => Self::Nobody,
            (true, false, _) => Self::OnlyPassword,
            (true, true, true) => Self::AskOrPassword,
            (true, true, false) => Self::Ask,
        }
    }

    pub const fn needs_password(self) -> bool {
        matches!(self, Self::AskOrPassword | Self::OnlyPassword)
    }

    pub const fn hosting(self) -> bool {
        !matches!(self, Self::Nobody)
    }

    pub const fn may_ask(self) -> bool {
        matches!(self, Self::Ask | Self::AskOrPassword)
    }

    /// What happens when a device connects that is not let in without asking.
    pub(crate) const fn rule_for_a_device(self) -> &'static str {
        match self {
            Self::Ask | Self::AskOrPassword => "Asks you each time",
            Self::OnlyPassword => "Needs the password",
            Self::Nobody => "Cannot connect",
        }
    }

    /// The same for all devices, while none is let in without asking.
    pub(crate) const fn rule_for_everyone(self) -> &'static str {
        match self {
            Self::Ask | Self::AskOrPassword => "Everyone is asked",
            Self::OnlyPassword => "Everyone needs the password",
            Self::Nobody => "Nobody can connect",
        }
    }

    fn choice(self) -> AccessChoice {
        let [label, short_label, meaning, detail] = match self {
            Self::Ask => [
                "Anyone I allow",
                "Anyone I allow",
                "You are asked each time",
                "You see who it is and choose what they can do",
            ],
            Self::AskOrPassword => [
                "Anyone I allow, or with a password",
                "With a password too",
                "You are asked, unless they have the password",
                "The password works when nobody is here",
            ],
            Self::OnlyPassword => [
                "Only with a password",
                "Only with a password",
                "They need the password",
                "You are never asked, the password is enough",
            ],
            Self::Nobody => [
                "Nobody",
                "Nobody",
                self.rule_for_everyone(),
                "Your ID stops working until you change this",
            ],
        }
        .map(str::to_owned);
        AccessChoice {
            access: self,
            label,
            short_label,
            meaning,
            detail,
        }
    }
}

/// What is wrong with a new password, or nothing.
pub fn password_problem(password: &str, repeated: &str) -> Option<&'static str> {
    match validate_access_password(password) {
        Err(PasswordPolicyError::TooShort) => Some("Use at least 8 characters."),
        Err(PasswordPolicyError::TooLong) => Some("Use at most 128 characters."),
        Err(PasswordPolicyError::TooCommon) => {
            Some("Too many people use this password. Choose another.")
        }
        Err(PasswordPolicyError::SingleCharacter) => Some("Use more than one character."),
        Ok(()) if password != repeated => Some("The two passwords are different."),
        Ok(()) => None,
    }
}

// ---------------------------------------------------------------- what someone may do

/// "See, hear and control" or "See only".
pub(crate) fn main_rights(permissions: PermissionSet) -> String {
    let main = [Permission::Sound, Permission::ControlInput];
    let main = permissions.intersect(main.into_iter().collect());
    all_rights(main)
}

/// "See, hear, control and files"
pub(crate) fn all_rights(permissions: PermissionSet) -> String {
    let more = allowed_words(permissions, ["hear", "control", "clipboard", "files"]);
    match more.as_slice() {
        [] => "See only".to_owned(),
        _ => sentence("See", &more),
    }
}

/// Below the word "Password": "With it they see, hear, control and share the clipboard".
pub fn password_rights(permissions: PermissionSet, password_set: bool) -> String {
    if !password_set {
        return "None is set yet".to_owned();
    }
    let more = allowed_words(
        permissions,
        ["hear", "control", "share the clipboard", "send files"],
    );
    match more.as_slice() {
        [] => "With it they only see this screen".to_owned(),
        _ => sentence("With it they see", &more),
    }
}

/// The word for each right that is allowed, in the order sound, control, clipboard, files.
fn allowed_words(permissions: PermissionSet, words: [&'static str; 4]) -> Vec<&'static str> {
    [
        Permission::Sound,
        Permission::ControlInput,
        Permission::Clipboard,
        Permission::FileTransfer,
    ]
    .into_iter()
    .zip(words)
    .filter(|(permission, _)| permissions.allows(*permission))
    .map(|(_, word)| word)
    .collect()
}

/// "See" and ["control", "files"] become "See, control and files".
fn sentence(start: &str, words: &[&str]) -> String {
    match words.split_last() {
        None => start.to_owned(),
        Some((last, [])) => format!("{start} and {last}"),
        Some((last, others)) => format!("{start}, {} and {last}", others.join(", ")),
    }
}

// ---------------------------------------------------------------- during a session

/// Why nothing of `device` is heard, although it is allowed and switched on.
pub(crate) fn no_sound(problem: SoundProblem, device: &str) -> String {
    match problem {
        SoundProblem::NoOutput => format!("{device} has no sound output"),
        SoundProblem::OtherDirection => {
            format!("You hear {device} only while it does not hear you")
        }
        SoundProblem::NotRecorded => format!("The sound of {device} cannot be recorded"),
        SoundProblem::SlowNetwork => "The network is too slow for sound now".to_owned(),
    }
}

/// A key combination a person can send, or a button of a phone. `id` stays the same when the
/// words change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyAction {
    pub id: String,
    pub label: String,
    /// "Ctrl Alt Del", or empty on a phone.
    pub keys: String,
    /// The keys as evdev codes: pressed in this order, released the other way round.
    pub codes: Vec<u16>,
}

type KeyRow = (&'static str, &'static str, &'static str, &'static [u16]);

const CTRL: u16 = 29;
const SHIFT: u16 = 42;
const ALT: u16 = 56;
const WIN: u16 = 125;
const PRINT_SCREEN: u16 = 99;

const COPY_AND_PASTE: [KeyRow; 2] = [
    ("copy", "Copy", "Ctrl C", &[CTRL, 46]),
    ("paste", "Paste", "Ctrl V", &[CTRL, 47]),
];
const SECURITY_SCREEN: KeyRow = (
    "securityScreen",
    "Security screen",
    "Ctrl Alt Del",
    &[CTRL, ALT, 111],
);
const COMPUTER_KEYS: [KeyRow; 7] = [
    (
        "taskManager",
        "Task Manager",
        "Ctrl Shift Esc",
        &[CTRL, SHIFT, 1],
    ),
    ("switchWindows", "Switch windows", "Alt Tab", &[ALT, 15]),
    ("closeWindow", "Close window", "Alt F4", &[ALT, 62]),
    ("startMenu", "Start menu", "Win", &[WIN]),
    ("showDesktop", "Show desktop", "Win D", &[WIN, 32]),
    ("lock", "Lock", "Win L", &[WIN, 38]),
    ("printScreen", "Print Screen", "PrtSc", &[PRINT_SCREEN]),
];
/// A phone turns these keys into actions of its system.
const PHONE_KEYS: [KeyRow; 4] = [
    ("notifications", "Notifications", "", &[444]),
    ("lockScreen", "Lock screen", "", &[152]),
    ("screenshot", "Take a screenshot", "", &[PRINT_SCREEN]),
    ("powerMenu", "Power menu", "", &[116]),
];
const PHONE_BUTTONS: [KeyRow; 3] = [
    ("back", "Back", "", &[158]),
    ("home", "Home", "", &[172]),
    ("recent", "Recent", "", &[580]),
];

/// The keys to offer for a device of system `there`, on a device of system `here`.
pub fn key_actions(there: Platform, here: Platform) -> Vec<KeyAction> {
    if kind_of(there) == "phone" {
        key_list(&PHONE_KEYS)
    } else if kind_of(here) == "phone" {
        // A phone has no keyboard to press these with.
        [key_list(&COPY_AND_PASTE), computer_keys(there)].concat()
    } else {
        computer_keys(there)
    }
}

fn computer_keys(there: Platform) -> Vec<KeyAction> {
    // Windows ignores Ctrl Alt Del from a program (KNOWN_ISSUES KI-04), so it is not offered.
    if there == Platform::Windows {
        key_list(&COMPUTER_KEYS)
    } else {
        [key_list(&[SECURITY_SCREEN]), key_list(&COMPUTER_KEYS)].concat()
    }
}

/// The buttons that are always there for a device of system `there`. A computer has none.
pub fn phone_buttons(there: Platform) -> Vec<KeyAction> {
    if kind_of(there) == "phone" {
        key_list(&PHONE_BUTTONS)
    } else {
        Vec::new()
    }
}

fn key_list(rows: &[KeyRow]) -> Vec<KeyAction> {
    rows.iter()
        .map(|(id, label, keys, codes)| KeyAction {
            id: (*id).to_owned(),
            label: (*label).to_owned(),
            keys: (*keys).to_owned(),
            codes: codes.to_vec(),
        })
        .collect()
}

// ---------------------------------------------------------------- choices

/// How the picture of the other device is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    Smooth,
    #[default]
    Balanced,
    Sharp,
}

impl Quality {
    pub fn video(self) -> VideoSettings {
        let (frames_per_second, kbit_per_second) = match self {
            Self::Smooth => (60, 6_000),
            Self::Balanced => (30, 8_000),
            Self::Sharp => (24, 20_000),
        };
        VideoSettings::clamped(frames_per_second, kbit_per_second)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// One choice of a list. `id` is what the app stores or sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

fn choices<const N: usize>(pairs: [[&str; 2]; N]) -> Vec<Choice> {
    pairs
        .into_iter()
        .map(|[id, label]| Choice {
            id: id.to_owned(),
            label: label.to_owned(),
        })
        .collect()
}

/// Every fixed list and sentence that the screens of one app share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Words {
    /// The name of the app in every sentence.
    pub company: String,
    /// "computer" or "phone"
    pub here: String,
    pub access: Vec<AccessChoice>,
    pub qualities: Vec<Choice>,
    pub themes: Vec<Choice>,
    pub log_filters: Vec<Choice>,
    /// "Hear what this computer plays"
    pub may_hear: String,
    /// "Use the mouse and keyboard", or on a phone "Tap and type here".
    pub may_control: String,
    pub may_clipboard: String,
    pub may_files: String,
    pub not_saved: String,
    pub nothing_found: String,
    /// The name that was typed does not say for sure which device is meant.
    pub several_found: String,
    pub no_network: String,
    /// In the empty list of devices, before the first connection.
    pub first_start: String,
    /// What the two ways to touch the screen of a computer do, for the settings of a phone.
    pub mouse_hint: String,
    pub touch_hint: String,
    /// Below "Share the sound" in the settings.
    pub sound_hint: String,
}

impl Words {
    pub fn new(brand: &Brand, here: Platform) -> Self {
        let on_a_phone = kind_of(here) == "phone";
        let kind = kind_of(here);
        Self {
            company: brand.name.clone(),
            here: kind_of(here).to_owned(),
            access: Access::ALL.into_iter().map(Access::choice).collect(),
            qualities: choices([
                ["smooth", "Smooth motion"],
                ["balanced", "Balanced"],
                ["sharp", "Sharp text"],
            ]),
            themes: choices([
                ["system", "Same as the system"],
                ["light", "Light"],
                ["dark", "Dark"],
            ]),
            log_filters: choices([
                ["all", "Everything"],
                ["visit", "Visits"],
                ["failed", "Failed sign-ins"],
                ["file", "Files"],
                ["change", "Changes"],
            ]),
            may_hear: format!("Hear what this {kind} plays"),
            may_control: if on_a_phone {
                "Tap and type here"
            } else {
                "Use the mouse and keyboard"
            }
            .to_owned(),
            may_clipboard: "Share the clipboard".to_owned(),
            may_files: "Send and receive files".to_owned(),
            not_saved: "This could not be saved. Try again.".to_owned(),
            nothing_found: format!(
                "No saved device matches. {} Connect to use this as an ID or address.",
                if on_a_phone { "Tap" } else { "Press" }
            ),
            several_found: "Choose the device you mean.".to_owned(),
            no_network: "No network".to_owned(),
            first_start: "Computers you connect to stay here. Others on your network show up by \
                          themselves."
                .to_owned(),
            mouse_hint: "Drag to move the pointer, tap to click".to_owned(),
            touch_hint: "Tap exactly where you want to click".to_owned(),
            sound_hint: format!(
                "Others hear what this {kind} plays, also when it is muted. Never the \
                 microphone.{}",
                if here == Platform::Android {
                    " Android still asks to record audio."
                } else {
                    ""
                }
            ),
        }
    }
}

/// Shown when the app cannot start at all.
pub fn cannot_start(brand: &Brand) -> String {
    format!(
        "{} could not start. Open it again. If this keeps happening, install it again.",
        brand.name
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::password_policy::{MAX_PASSWORD_CHARS, MIN_PASSWORD_CHARS};

    #[test]
    fn who_can_connect_is_one_choice_of_three_settings() {
        let access = |hosting, may_ask, password_set| {
            Access::from_settings(AccessSettings {
                hosting,
                may_ask,
                password_set,
            })
        };
        assert_eq!(access(true, true, false), Access::Ask);
        assert_eq!(access(true, true, true), Access::AskOrPassword);
        assert_eq!(access(true, false, true), Access::OnlyPassword);
        assert_eq!(access(true, false, false), Access::OnlyPassword);
        assert_eq!(access(false, true, true), Access::Nobody);
        assert!(Access::OnlyPassword.needs_password() && !Access::Ask.needs_password());
    }

    #[test]
    fn a_new_password_is_checked() {
        assert_eq!(
            password_problem("short", "short"),
            Some("Use at least 8 characters.")
        );
        assert_eq!(
            password_problem("long enough", "long enuogh"),
            Some("The two passwords are different.")
        );
        assert_eq!(password_problem("long enough", "long enough"), None);
    }

    #[test]
    fn the_numbers_in_the_password_messages_are_the_ones_of_the_rules() {
        let problem = |password: &str| password_problem(password, password).unwrap_or_default();
        let minimum = MIN_PASSWORD_CHARS.to_string();
        let maximum = MAX_PASSWORD_CHARS.to_string();
        assert!(problem("short").contains(&minimum));
        assert!(problem(&"ab".repeat(MAX_PASSWORD_CHARS)).contains(&maximum));
        assert!(problem("Password1").contains("Choose another"));
        assert!(problem("zzzzzzzzz").contains("more than one"));
    }

    #[test]
    fn rights_read_like_a_sentence() {
        let see = PermissionSet::view_only();
        let control = see.with(Permission::ControlInput);
        assert_eq!(all_rights(see), "See only");
        assert_eq!(all_rights(control), "See and control");
        assert_eq!(
            all_rights(control.with(Permission::FileTransfer)),
            "See, control and files"
        );
        assert_eq!(
            all_rights(PermissionSet::all()),
            "See, hear, control, clipboard and files"
        );
        assert_eq!(main_rights(PermissionSet::all()), "See, hear and control");
        assert_eq!(main_rights(PermissionSet::view_only()), "See only");
        assert_eq!(
            password_rights(PermissionSet::usual(), true),
            "With it they see, hear, control and share the clipboard"
        );
        assert_eq!(
            password_rights(control.with(Permission::Clipboard), true),
            "With it they see, control and share the clipboard"
        );
        assert_eq!(
            password_rights(see, true),
            "With it they only see this screen"
        );
        assert_eq!(password_rights(see, false), "None is set yet");
    }

    #[test]
    fn whoever_shares_the_sound_knows_what_that_means() {
        let words = |here| Words::new(&Brand::default(), here);
        let computer = words(Platform::Windows);
        assert_eq!(computer.may_hear, "Hear what this computer plays");
        assert!(computer.sound_hint.ends_with("Never the microphone."));
        let phone = words(Platform::Android);
        assert_eq!(phone.may_hear, "Hear what this phone plays");
        assert!(phone.sound_hint.ends_with("asks to record audio."));
    }

    #[test]
    fn on_a_phone_people_tap() {
        let words = |here| Words::new(&Brand::default(), here);
        assert!(
            words(Platform::Android)
                .nothing_found
                .contains("Tap Connect")
        );
        assert!(
            words(Platform::Linux)
                .nothing_found
                .contains("Press Connect")
        );
        assert_eq!(words(Platform::Ios).may_control, "Tap and type here");
    }

    #[test]
    fn only_a_phone_offers_copy_and_paste_as_buttons() {
        let first = |there, here| key_actions(there, here).remove(0).label;
        assert_eq!(first(Platform::Windows, Platform::Android), "Copy");
        assert_eq!(first(Platform::Windows, Platform::Linux), "Task Manager");
        assert_eq!(first(Platform::Android, Platform::Linux), "Notifications");
        assert_eq!(phone_buttons(Platform::Android).len(), 3);
        assert!(phone_buttons(Platform::Windows).is_empty());
    }

    #[test]
    fn the_security_screen_is_offered_only_where_it_can_be_opened() {
        for here in [Platform::Linux, Platform::Android, Platform::Ios] {
            let offers = |there| {
                let keys = key_actions(there, here);
                keys.iter().any(|key| key.keys == "Ctrl Alt Del")
            };
            assert!(offers(Platform::Linux) && !offers(Platform::Windows));
        }
    }
}
