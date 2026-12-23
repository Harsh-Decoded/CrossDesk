//! People who are connected to this device right now.

use cdrp_application::host::ActiveSessionInfo;
use cdrp_domain::AuthMethod;
use serde::Serialize;

use crate::devices::address_text;
use crate::remote::Rights;
use crate::time::{LocalClock, Moment};
use crate::words::system_name;

/// One connected person, in the list and on their own page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub session_id: String,
    pub device_id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    pub address: String,
    pub rights: Rights,
    /// "Controls, since 09:14"
    pub summary: String,
    /// "Linux, connected since 09:14"
    pub about: String,
    /// "Without asking" or "You allowed it at 10:02"
    pub how: String,
    /// The name of the "End" button for a screen reader.
    pub end_label: String,
}

/// Everybody who is connected.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct People {
    /// Whoever came first is first.
    pub persons: Vec<Person>,
    /// "3 connected"
    pub title: String,
    /// "1 controls, 2 watch"
    pub summary: String,
}

impl People {
    pub(crate) fn new(sessions: &[ActiveSessionInfo], clock: &dyn LocalClock) -> Self {
        let persons: Vec<Person> = sessions
            .iter()
            .map(|session| Person::new(session, clock))
            .collect();
        let controlling = persons
            .iter()
            .filter(|person| person.rights.control)
            .count();
        let watching = persons.len() - controlling;
        let summary: Vec<String> = [
            (controlling, "controls", "control"),
            (watching, "watches", "watch"),
        ]
        .into_iter()
        .filter(|(count, _, _)| *count > 0)
        .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
        .collect();
        Self {
            title: format!("{} connected", persons.len()),
            summary: summary.join(", "),
            persons,
        }
    }
}

impl Person {
    pub(crate) fn new(session: &ActiveSessionInfo, clock: &dyn LocalClock) -> Self {
        let started = Moment::new(clock, session.started_unix);
        let since = started.since();
        let rights = Rights::from(session.permissions);
        let name = session.viewer.name.to_string();
        Self {
            session_id: session.session_id.to_string(),
            device_id: session.viewer.fingerprint.device_id().to_string(),
            platform: session.viewer.platform.as_str().to_owned(),
            address: address_text(&session.address, None),
            rights,
            summary: format!(
                "{}, since {since}",
                if rights.control {
                    "Controls"
                } else {
                    "Watches"
                }
            ),
            about: format!(
                "{}, connected since {since}",
                system_name(session.viewer.platform)
            ),
            how: match session.method {
                AuthMethod::TrustedDevice => "Without asking".to_owned(),
                AuthMethod::Password => "With the password".to_owned(),
                AuthMethod::Attended => format!("You allowed it at {}", started.clock_time()),
            },
            end_label: format!("End the session with {name}"),
            name,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::time::tests::{NOW, StoppedClock};
    use cdrp_domain::{
        DeviceFingerprint, DeviceInfo, DeviceName, PermissionSet, Platform, SessionId,
    };

    pub(crate) fn session(name: &str, permissions: PermissionSet) -> ActiveSessionInfo {
        ActiveSessionInfo {
            session_id: SessionId::new(),
            viewer: DeviceInfo {
                fingerprint: DeviceFingerprint::from_bytes([1; 32]),
                name: DeviceName::new(name).unwrap(),
                platform: Platform::Linux,
            },
            method: AuthMethod::Attended,
            permissions,
            address: "192.168.1.77:51234".to_owned(),
            started_unix: NOW - 43 * 60,
        }
    }

    pub(crate) fn people(sessions: &[ActiveSessionInfo]) -> People {
        People::new(sessions, &StoppedClock(NOW))
    }

    #[test]
    fn a_person_is_described_in_plain_words() {
        let person = people(&[session("Ana's laptop", PermissionSet::all())])
            .persons
            .remove(0);
        assert_eq!(person.summary, "Controls, since 10:02");
        assert_eq!(person.about, "Linux, connected since 10:02");
        assert_eq!(person.how, "You allowed it at 10:02");
        assert_eq!(person.address, "192.168.1.77");
        assert_eq!(person.end_label, "End the session with Ana's laptop");
        assert!(person.rights.control && person.rights.clipboard && person.rights.files);
    }

    #[test]
    fn several_people_are_counted() {
        let control = session("A", PermissionSet::all());
        let watch = session("B", PermissionSet::view_only());
        let summary = |sessions: &[ActiveSessionInfo]| people(sessions).summary;
        assert_eq!(summary(std::slice::from_ref(&control)), "1 controls");
        assert_eq!(
            summary(&[control.clone(), watch.clone(), watch.clone()]),
            "1 controls, 2 watch"
        );
        assert_eq!(
            summary(&[control.clone(), control.clone(), watch.clone()]),
            "2 control, 1 watches"
        );
        assert_eq!(people(&[control, watch]).title, "2 connected");
    }
}
