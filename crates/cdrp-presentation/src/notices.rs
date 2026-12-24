//! What the system shows for the app: notices, and the menu of the tray icon.

use cdrp_domain::Platform;
use serde::Serialize;

use crate::brand::Brand;
use crate::people::{People, Person};
use crate::words::kind_of;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub title: String,
    pub text: String,
    /// The button, if there is one.
    pub action: Option<String>,
}

impl Notice {
    fn new(title: String, text: impl Into<String>) -> Self {
        Self {
            title,
            text: text.into(),
            action: None,
        }
    }

    pub(crate) fn someone_asks(brand: &Brand, name: &str) -> Self {
        Self::new(
            format!("{name} wants to connect"),
            format!("Open {} to allow or decline.", brand.name),
        )
    }

    /// On a computer, when someone connects.
    pub(crate) fn connected(person: &Person) -> Self {
        let text = match (person.controls, person.rights.hear) {
            (true, true) => "It can use the mouse and keyboard, and hear this computer.",
            (true, false) => "It can use the mouse and keyboard.",
            (false, true) => "It can watch and hear.",
            (false, false) => "It can only watch.",
        };
        Self::new(format!("{} is connected", person.name), text)
    }

    /// On the page of this device, while its screen cannot be captured.
    pub(crate) fn no_screen(here: Platform) -> Self {
        Self::new(
            "Others cannot see this screen".to_owned(),
            format!(
                "This session does not allow screen capture, so nobody can connect here. You can \
                 still connect to other {}s.",
                kind_of(here)
            ),
        )
    }

    /// On the page of this device, while another program uses its port.
    pub(crate) fn port_taken(here: Platform, port: u16) -> Self {
        let text = if kind_of(here) == "phone" {
            format!("Another app uses port {port}. Close it and try again.")
        } else {
            format!("Another program uses port {port}. Choose another port in the settings.")
        };
        Self::new("Others cannot connect".to_owned(), text)
    }

    /// On a computer, when the app was started by the system.
    pub(crate) fn running(brand: &Brand) -> Self {
        Self::new(
            format!("{} is running", brand.name),
            "It started when you signed in. Open it from the tray.",
        )
    }

    /// On a phone, as long as others can reach it.
    pub(crate) fn lasting(brand: &Brand, people: &People) -> Self {
        let (notice, action) = match people.persons.as_slice() {
            [] => (
                Self::new(
                    "Others can reach this phone".to_owned(),
                    format!("Open {} to change who can connect.", brand.name),
                ),
                "Turn off",
            ),
            [person] => {
                let text = match (person.controls, person.rights.hear) {
                    (true, true) => "It can tap, type and hear.",
                    (true, false) => "It can tap and type.",
                    (false, true) => "It can watch and hear.",
                    (false, false) => "It can only watch.",
                };
                (
                    Self::new(format!("{} is connected", person.name), text),
                    "End session",
                )
            }
            _ => (
                Self::new(people.title.clone(), people.summary.clone()),
                "End all",
            ),
        };
        Self {
            action: Some(action.to_owned()),
            ..notice
        }
    }

    /// On a phone, when Android ended the sharing.
    pub(crate) fn stopped_by_android(brand: &Brand) -> Self {
        Self::new(
            "Nobody can connect any more".to_owned(),
            format!(
                "Android stopped sharing this screen. Open {} to turn it on again.",
                brand.name
            ),
        )
    }

    /// On an Android phone in a session, while the list of files of Android is in front.
    pub(crate) fn choosing_files(device: &str) -> Self {
        Self::new(
            format!("Connected to {device}"),
            "Choose the files to paste there.",
        )
    }

    /// On the first page of an iPhone, as long as iOS does not let the app look for devices.
    /// `device` is what the person calls it: "iPhone" or "iPad".
    pub(crate) fn network_refused(brand: &Brand, device: &str) -> Self {
        Self {
            action: Some("Open settings".to_owned()),
            ..Self::new(
                format!("This {device} may not look for others"),
                format!(
                    "Allow the local network for {} in the settings of the {device}.",
                    brand.name
                ),
            )
        }
    }
}

/// What an Android phone says beside "Who can connect", because Android has the last word there.
#[derive(Debug, Clone, PartialEq, Eq)]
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

impl AndroidHints {
    pub(crate) fn new(brand: &Brand) -> Self {
        let company = &brand.name;
        Self {
            refused: Notice::new(
                "Android did not allow it".to_owned(),
                "Others can connect once you choose again and confirm Android’s question.",
            ),
            only_watching: Notice {
                action: Some("Open Accessibility settings".to_owned()),
                ..Notice::new(
                    "Others can only watch".to_owned(),
                    format!(
                        "To let them tap and type, turn on {company} in Android’s Accessibility \
                         settings."
                    ),
                )
            },
            notices_off: Notice {
                action: Some("Allow notices".to_owned()),
                ..Notice::new(
                    "Notices are off".to_owned(),
                    "Outside this app, nothing shows who is connected or who asks.",
                )
            },
            sound_refused: Notice {
                action: Some("Open Android’s settings".to_owned()),
                ..Notice::new(
                    "Android did not allow it".to_owned(),
                    "Allow “Microphone” in Android’s settings. There is no permission for the \
                     sound alone. The microphone stays off.",
                )
            },
            covered: Notice::new(
                "Another app covers this question".to_owned(),
                "Close it first, then answer.",
            ),
            after_restart: format!("After a restart, open {company} once. Android asks you again."),
        }
    }
}

/// The menu of the tray icon, in the order of its entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayMenu {
    /// What the icon says to a screen reader, or when the mouse is on it.
    pub tooltip: String,
    /// "Copy ID K7QM-2XAD-4FTR", if others can connect to this device.
    pub copy_id: Option<String>,
    pub end: Vec<EndEntry>,
    /// Only if there is more than one person.
    pub end_all: Option<String>,
    pub open: String,
    pub quit: String,
}

/// Ends the session of one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndEntry {
    pub session_id: String,
    pub label: String,
}

impl TrayMenu {
    /// `own_id` is `None` if nobody can connect to this device.
    pub(crate) fn new(brand: &Brand, own_id: Option<&str>, people: &People) -> Self {
        let persons = &people.persons;
        Self {
            tooltip: match persons.as_slice() {
                [] => brand.name.clone(),
                [person] => format!("{}: {} is connected", brand.name, person.name),
                _ => format!("{}: {}", brand.name, people.title),
            },
            copy_id: own_id.map(|id| format!("Copy ID {id}")),
            end: persons
                .iter()
                .map(|person| EndEntry {
                    session_id: person.session_id.clone(),
                    label: format!("End session with {}", person.name),
                })
                .collect(),
            end_all: (persons.len() > 1).then(|| "End all sessions".to_owned()),
            open: format!("Open {}", brand.name),
            quit: match own_id {
                Some(_) => "Quit, so nobody can connect",
                None => "Quit",
            }
            .to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::tests::{people, session};
    use cdrp_domain::{Permission, PermissionSet};

    fn brand() -> Brand {
        Brand::named("Oakfen Health")
    }

    fn crowd(controlling: usize, watching: usize) -> People {
        let control = session("Ana's laptop", PermissionSet::all());
        let watch = session("Front desk PC", PermissionSet::view_only());
        let mut sessions = vec![control; controlling];
        sessions.extend(vec![watch; watching]);
        people(&sessions)
    }

    #[test]
    fn the_lasting_notice_says_who_is_there_and_ends_it() {
        let lasting = |controlling, watching| {
            let notice = Notice::lasting(&brand(), &crowd(controlling, watching));
            (notice.title, notice.text, notice.action.unwrap())
        };
        let is = |title: &str, text: &str, action: &str| {
            (title.to_owned(), text.to_owned(), action.to_owned())
        };
        assert_eq!(
            lasting(0, 0),
            is(
                "Others can reach this phone",
                "Open Oakfen Health to change who can connect.",
                "Turn off"
            )
        );
        assert_eq!(
            lasting(1, 0),
            is(
                "Ana's laptop is connected",
                "It can tap, type and hear.",
                "End session"
            )
        );
        assert_eq!(
            lasting(1, 2),
            is("3 connected", "1 controls, 2 watch", "End all")
        );
        assert_eq!(lasting(0, 1).1, "It can only watch.");
    }

    #[test]
    fn an_android_phone_says_what_android_still_wants() {
        let hints = AndroidHints::new(&brand());
        assert_eq!(hints.refused.action, None);
        assert!(hints.only_watching.text.contains("turn on Oakfen Health"));
        assert!(hints.only_watching.action.is_some());
        assert_eq!(hints.notices_off.action.as_deref(), Some("Allow notices"));
        let sound = hints.sound_refused;
        assert_eq!(sound.action.as_deref(), Some("Open Android’s settings"));
        assert!(sound.text.ends_with("The microphone stays off."));
        assert_eq!(hints.covered.action, None);
        assert!(hints.after_restart.contains("open Oakfen Health once"));
    }

    #[test]
    fn an_iphone_says_how_it_can_look_for_others() {
        let notice = Notice::network_refused(&brand(), "iPad");
        assert_eq!(notice.title, "This iPad may not look for others");
        assert_eq!(
            notice.text,
            "Allow the local network for Oakfen Health in the settings of the iPad."
        );
        assert_eq!(notice.action.as_deref(), Some("Open settings"));
    }

    #[test]
    fn a_phone_that_chooses_files_says_that_the_session_goes_on() {
        let notice = Notice::choosing_files("Front desk PC");
        assert_eq!(notice.title, "Connected to Front desk PC");
        assert_eq!(notice.text, "Choose the files to paste there.");
        assert_eq!(notice.action, None);
    }

    #[test]
    fn a_computer_says_what_the_new_person_can_do() {
        let text = |people: People| Notice::connected(&people.persons[0]).text;
        assert_eq!(
            text(crowd(1, 0)),
            "It can use the mouse and keyboard, and hear this computer."
        );
        assert_eq!(text(crowd(0, 1)), "It can only watch.");
        let one = |permissions| people(&[session("Studio", permissions)]);
        let see = PermissionSet::view_only();
        assert_eq!(
            text(one(see.with(Permission::Sound))),
            "It can watch and hear."
        );
        assert_eq!(
            text(one(see.with(Permission::ControlInput))),
            "It can use the mouse and keyboard."
        );
    }

    #[test]
    fn the_tray_ends_one_person_or_all() {
        let menu = TrayMenu::new(&brand(), Some("K7QM-2XAD-4FTR"), &crowd(1, 1));
        assert_eq!(menu.copy_id.as_deref(), Some("Copy ID K7QM-2XAD-4FTR"));
        assert_eq!(menu.end[1].label, "End session with Front desk PC");
        assert_eq!(menu.end_all.as_deref(), Some("End all sessions"));
        assert_eq!(menu.tooltip, "Oakfen Health: 2 connected");
        assert_eq!(menu.quit, "Quit, so nobody can connect");

        let one = TrayMenu::new(&brand(), None, &crowd(1, 0));
        assert_eq!((one.end.len(), one.end_all), (1, None));
        assert_eq!((one.copy_id, one.quit.as_str()), (None, "Quit"));
        assert_eq!(one.tooltip, "Oakfen Health: Ana's laptop is connected");
    }
}
